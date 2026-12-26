//! What an assistant did, as the list that a person reads: one row for each run, each event that was left, and each thing that waits for them.
//!
//! This is a PROJECTION. Nothing here is stored, and nothing is made up: the rows are made from what the tasks and the triggers already keep (`assistant_triggers::history`), so there is one
//! record of what happened and never a second one that could disagree with it, no model writes a summary of it, and no transcript is copied into it: a row says what the record says, with the way
//! back to the Thread (`Source`) and nothing of what was said in it. A row has the id of the event itself (`Row::id`), so that the same event is the same row however often the list is made.
//!
//! Three things are kept apart that are easily taken for one. What an event did (`Outcome`) tells a run that finished from one that failed, from one that waits for a person, and from an event that was
//! left (nothing changed, a limit was used, the agent cannot be used, the computer was asleep): only the first three ask something of a person, and none of the rest is a failure. What was LEFT
//! BY A LIMIT is told apart from what was SPENT: a limit counts runs, and spend (`Spend`) counts what the agent said a run cost. And spend has three words that are never one: nothing was asked of a
//! model (`NoRequest`: certain), a model may have been asked and nobody said what it cost (`Unknown`), and what the agent reported (`Reported`, which may itself be none).

use super::record::Source;

/// Why an event was left and nothing was started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The last run of the same trigger is going or waits for a yes.
    Busy,
    /// A limit of runs (the trigger's, the assistant's or the person's) is used.
    Limit,
    /// More came at one moment than one run covers.
    Coalesced,
    /// The agent that does the work cannot be used now.
    Agent,
    /// The folder's budget is spent.
    Budget,
    /// Cursio could not look or do what was needed.
    Trouble,
    /// The assistant may not work here any more.
    Scope,
    /// What it would run as is not what it was switched on for.
    Changed,
}

impl Why {
    pub fn words(self) -> &'static str {
        match self {
            Why::Busy => "the last run was not over",
            Why::Limit => "a limit of runs was used",
            Why::Coalesced => "more came than one run covers",
            Why::Agent => "the agent could not be used",
            Why::Budget => "the budget was spent",
            Why::Trouble => "Cursio could not look",
            Why::Scope => "the assistant may not work here",
            Why::Changed => "what it runs as had changed",
        }
    }
}

/// Which of six things an event was. They are told apart so that a person never reads one as another: a look that found nothing is no failure, a computer that slept is no refusal of a person, and a run
/// that waits for a yes has not failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The work is going, or it finished and said what it did.
    Worked,
    /// Nothing was new, so nothing was done and no model was asked.
    Unchanged,
    /// It could not be done now, for a reason that is nobody's failure: the computer slept, the network was down, a limit was used, the agent cannot be used. It comes again by itself where it can.
    Unavailable,
    /// It waits for the person: a yes, an answer, a blocker, or a run that cannot be told.
    WaitingForYou,
    /// The work itself failed or went on too long.
    Failed,
    /// A person stopped it.
    Stopped,
}

/// What became of one event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Its Thread finished and said what it did. That says the Thread ended, and nothing of whether what it was asked to check is well.
    Finished,
    /// Its Thread is working.
    Running,
    /// Something waits for the person: a yes, an answer, a blocker.
    Waiting,
    /// It ended with an error of its own.
    Failed,
    /// It went on longer than its time while the computer was awake.
    TimedOut,
    /// A person stopped it, or its Thread was interrupted.
    Stopped,
    /// The computer was off or asleep when it was due: nothing was run, and that is no failure.
    Asleep,
    /// It could not run for want of a network, which says nothing of whether it works.
    Offline,
    /// It cannot be told whether it started: it is not started again by itself.
    Unsure,
    /// A look found nothing new: nothing was asked of a model.
    Unchanged,
    /// The event was left, for this reason.
    Left(Why),
}

impl Outcome {
    /// Which of the six things it was.
    pub fn kind(self) -> Kind {
        match self {
            Outcome::Finished | Outcome::Running => Kind::Worked,
            Outcome::Unchanged | Outcome::Left(Why::Coalesced) => Kind::Unchanged,
            Outcome::Asleep | Outcome::Offline | Outcome::Left(_) => Kind::Unavailable,
            Outcome::Waiting | Outcome::Unsure => Kind::WaitingForYou,
            Outcome::Failed | Outcome::TimedOut => Kind::Failed,
            Outcome::Stopped => Kind::Stopped,
        }
    }

    /// What it was, in a few plain words.
    pub fn words(self) -> &'static str {
        match self {
            Outcome::Finished => "finished",
            Outcome::Running => "running",
            Outcome::Waiting => "waiting for you",
            Outcome::Failed => "failed",
            Outcome::TimedOut => "took longer than it may",
            Outcome::Stopped => "stopped",
            Outcome::Asleep => "the computer was off or asleep",
            Outcome::Offline => "there was no network",
            Outcome::Unsure => "not sure it started",
            Outcome::Unchanged => "nothing changed",
            Outcome::Left(why) => why.words(),
        }
    }

    /// Whether the person has something to do or to read because of it: a result, a question, or a run that cannot be told. An event that was left asks nothing of anyone and is never told.
    pub fn asks_the_person(self) -> bool {
        matches!(self, Outcome::Finished | Outcome::Waiting | Outcome::Failed | Outcome::TimedOut | Outcome::Unsure)
    }
}

/// What an event cost, as far as anyone said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spend {
    /// Nothing was asked of a model: the cost is none, and that is certain.
    NoRequest,
    /// A model may have been asked and the agent did not say what it cost: the cost is not known, and it is not none.
    Unknown,
    /// What the agent said: tokens and millionths of a US dollar, each only where it was said.
    Reported { tokens: Option<u64>, micro_usd: Option<u64> },
}

impl Spend {
    /// What an event came to: `asked` is whether a model may have been asked at all, and the figures are the ones that were reported, none where none were.
    pub fn of(asked: bool, tokens: Option<u64>, micro_usd: Option<u64>) -> Spend {
        if !asked {
            Spend::NoRequest
        } else if tokens.is_none() && micro_usd.is_none() {
            Spend::Unknown
        } else {
            Spend::Reported { tokens, micro_usd }
        }
    }
}

/// One line of the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The event itself, by what makes it the same event again (a run of a trigger, a task): the same id is the same row.
    pub id: String,
    /// When it happened, in seconds since 1970.
    pub at: i64,
    /// What it was about: the trigger's name, or the task's title.
    pub what: String,
    pub outcome: Outcome,
    /// The recorded cause and stage, independent of the current rule. Absent for on-demand tasks.
    pub wake: Option<(crate::assistant_triggers::record::Cause, crate::assistant_triggers::record::Stage)>,
    /// The record's own line of why, where it has one: one line, as it was kept.
    pub because: String,
    /// How many times the same event came again and was left.
    pub repeats: u32,
    pub spend: Spend,
    /// The Thread that did the work, where there is one, and the way back to it.
    pub source: Option<Source>,
    /// The trigger that woke it, by its id, where one did.
    pub trigger: Option<String>,
}
