//! What a screen, the Board or a command shows of a trigger: one plain value per trigger, made of the book and the clock and nothing else.
//!
//! It answers, for every trigger: what it waits for and when it is next due, what the last result was and in what words, why it skipped what it skipped, how many times a model was REALLY asked
//! (a skipped event, a duplicate, a look that found nothing and a run that waits for a yes ask none), what that cost where the agent said, and what it needs of a person. `Said` is the one word that
//! tells the states apart that a person must tell apart: nothing changed, skipped, the computer was asleep, offline, timed out, failed, paused by the person, paused by a guard, waiting for the person.
//! A computer that slept is `Asleep`, never `Failed`.
//!
//! Nothing here writes, asks a clock of its own or looks at a disk, so that what is shown is what the tests pinned.

use super::book::Book;
use super::event::{self, Source};
use super::limits::runs_today;
use super::record::{Cause, Missed, Pause, Quota, Receipt, Skip, Stage, State, Trigger, TriggerId};
use crate::assistant_tasks::id::OperationId;
use crate::assistants::id::AssistantId;

/// When a trigger is next to wake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Nothing is armed: it is switched off, paused or done, and the state says which.
    Off,
    /// A time: the next moment, in seconds since 1970. A moment that is past is due now.
    At(i64),
    /// A time that has no moment left.
    Never,
    /// Files: looked at while the program runs, about this often in seconds, and woken only by a change.
    Files { every: i64 },
    /// A pull request: woken by news from GitHub, which is listened to while the program runs.
    News,
}

/// What a person is to read of where a trigger stands, in one word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// Made and not switched on.
    Off,
    /// A one-time trigger that is over.
    Done,
    /// The person paused it.
    PausedByYou,
    /// It paused itself, for this reason.
    Paused(Pause),
    /// Something waits for the person: a yes, an answer, a blocker, a run that is not known to have started.
    WaitingForYou,
    /// A Thread is working on it.
    Running,
    /// The last run ended and said what it did.
    Finished,
    /// The last look found nothing new, so nothing was asked of anyone.
    NoChange,
    /// The last event was left, for this reason.
    Skipped(Skip),
    /// Moments passed while the computer was off or asleep: none was run, and that is not a failure.
    Asleep,
    /// The last run could not be made for want of a network.
    Offline,
    /// The last run went on past its time.
    TimedOut,
    /// The last run failed of its own accord.
    Failed,
    /// The last run was stopped by the person, or its Thread was interrupted.
    Stopped,
    /// Switched on and nothing has happened yet.
    Quiet,
}

/// One receipt, for a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub n: u64,
    pub at: i64,
    pub stage: Stage,
    pub skip: Option<Skip>,
    /// What it says, in a line: the stage, or why it was skipped, with the reason where there is one.
    pub words: String,
    pub task: Option<OperationId>,
    pub native: Option<String>,
}

impl Line {
    fn of(receipt: &Receipt) -> Line {
        let head = match receipt.skip {
            Some(skip) if receipt.stage == Stage::Skipped => skip.words(),
            _ => receipt.stage.words(),
        };
        let words = if receipt.why.is_empty() || receipt.stage == Stage::Skipped && receipt.skip.is_some_and(|skip| skip.words() == receipt.why) {
            head.to_string()
        } else {
            format!("{head}: {}", receipt.why)
        };
        Line { n: receipt.n, at: receipt.at, stage: receipt.stage, skip: receipt.skip, words, task: receipt.task.clone(), native: receipt.native.clone() }
    }
}

/// How many times, of those that are kept (the last few hundred wakes of all triggers).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Times a model may have been asked at all: a place was taken, a Thread was started, or it cannot be told.
    pub invoked: u32,
    /// Of those, the ones in the last 24 hours.
    pub today: u32,
    /// Skipped events, including time slots grouped on one line.
    pub skipped: u32,
    /// The same event coming again, which was left and asked nothing.
    pub repeats: u32,
    /// Last unanswered scheduled skip in this activation period. The instant is the latest slot in the group.
    pub held: Option<(i64, u32)>,
    /// Runs that wait for a yes, which asked nothing yet.
    pub waiting: u32,
}

/// What the runs cost, as far as the agent said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    /// How many runs said what they cost, and how many did not.
    pub reported: u32,
    pub unreported: u32,
    /// Sums over the runs that said; none where none did.
    pub tokens: Option<u64>,
    pub micro_usd: Option<u64>,
}

/// What this program saw of a trigger's looks since it started, which is not kept on disk: a look that finds nothing new writes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Looked {
    pub at: i64,
    /// Whether the last look found something new.
    pub news: bool,
    pub looks: u32,
    pub quiet: u32,
}

/// All of it, for one trigger.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub id: TriggerId,
    pub assistant: AssistantId,
    pub name: String,
    pub when: String,
    /// `State::words`.
    pub state: &'static str,
    /// The reason and the words of a pause, where it is paused.
    pub paused: Option<(Pause, String)>,
    pub said: Said,
    pub next: Next,
    /// The latest wake of any kind, and the latest that was a run.
    pub last: Option<Line>,
    pub last_run: Option<Line>,
    pub counts: Counts,
    pub cost: Cost,
    /// Runs that failed one after another, and how many it takes to pause.
    pub failures: usize,
    pub guard_after: usize,
    pub missed: Option<Missed>,
    /// Whether the definition as it is now has been tried by hand.
    pub tried: bool,
    pub quota: Quota,
    pub revision: u64,
    /// Looks since this program started.
    pub looked: Looked,
}

/// The time of `status`'s trigger, for a time: where it stands counted from its cursor.
fn next_of(one: &Trigger, now: i64) -> Next {
    if !one.is_enabled() {
        return Next::Off;
    }
    match Source::parse(&one.when) {
        Ok(Source::Time(spec)) => {
            let Ok(zone) = super::make::zone_of(one.tz.as_deref()) else { return Next::Never };
            let handled = match one.state {
                State::Enabled { since } => super::driver::clock::boundary(since, one.cursor.handled),
                _ => now,
            };
            match event::next_due(&spec, &zone, handled, now) {
                Some(at) => Next::At(at),
                None => Next::Never,
            }
        }
        Ok(Source::Files { .. }) => Next::Files { every: super::watch::LOOK_EVERY },
        Ok(Source::Github(_)) => Next::News,
        Err(_) => Next::Never,
    }
}

impl Book {
    /// What to show of a trigger; none for an id that is not in the book.
    pub fn status(&self, id: &TriggerId, now: i64, looked: Looked) -> Option<Status> {
        let one = self.get(id)?;
        let mine: Vec<&Receipt> = self.receipts_of(id).collect();
        let last = mine.last().map(|receipt| Line::of(receipt));
        let last_run = mine.iter().rev().find(|receipt| receipt.is_run()).map(|receipt| Line::of(receipt));
        let mut counts = Counts { today: runs_today(self, one, now), ..Counts::default() };
        let mut cost = Cost::default();
        for receipt in &mine {
            if let Cause::Time { due } = receipt.cause {
                // A timer never reuses a consumed slot. Its repeats are distinct earlier slots.
                counts.skipped = counts.skipped.saturating_add(receipt.repeats);
                if receipt.n > one.cursor.counted_from && receipt.n == one.cursor.seq && one.is_enabled()
                    && receipt.stage == Stage::Skipped
                    && matches!(receipt.skip, Some(Skip::Busy | Skip::Limit | Skip::Budget | Skip::Agent | Skip::Trouble))
                {
                    counts.held = Some((due, receipt.repeats.saturating_add(1)));
                }
            } else {
                counts.repeats = counts.repeats.saturating_add(receipt.repeats);
            }
            match receipt.stage {
                Stage::Skipped => counts.skipped = counts.skipped.saturating_add(1),
                Stage::Waiting => counts.waiting += 1,
                _ => {}
            }
            if receipt.invoked() {
                counts.invoked += 1;
                match receipt.spent.filter(|spent| spent.is_reported()) {
                    Some(spent) => {
                        cost.reported += 1;
                        cost.tokens = sum(cost.tokens, spent.tokens);
                        cost.micro_usd = sum(cost.micro_usd, spent.micro_usd);
                    }
                    None if receipt.stage != Stage::Claimed => cost.unreported += 1,
                    None => {}
                }
            }
        }
        let (failures, _) = self.failures_in_a_row(id);
        let paused = match &one.state {
            State::Paused { why, note, .. } => Some((*why, note.clone())),
            _ => None,
        };
        Some(Status {
            id: one.id.clone(),
            assistant: one.assistant.clone(),
            name: one.name.clone(),
            when: one.when.clone(),
            state: one.state.words(),
            said: said(one, &mine, looked),
            paused,
            next: next_of(one, now),
            last,
            last_run,
            counts,
            cost,
            failures,
            guard_after: crate::runs::GUARD_AFTER,
            missed: one.cursor.missed.clone(),
            tried: one.trial_current(),
            quota: one.quota,
            revision: one.revision,
            looked,
        })
    }

    /// Every trigger's status, in the order they were made.
    pub fn statuses(&self, now: i64, looked: impl Fn(&TriggerId) -> Looked) -> Vec<Status> {
        self.all().iter().filter_map(|one| self.status(&one.id, now, looked(&one.id))).collect()
    }
}

/// A sum where a figure may not have been reported: none stays none until one is.
fn sum(total: Option<u64>, part: Option<u64>) -> Option<u64> {
    match (total, part) {
        (None, None) => None,
        (total, part) => Some(total.unwrap_or(0).saturating_add(part.unwrap_or(0))),
    }
}

/// The one word. A trigger that is off, done or paused says so first, because that is what a person can act on. Then what is open, or waits for a person, outranks the lines that were written after
/// it (a hold behind a run that waits for a yes is not what a person has to see); only then is the newest line the last word.
fn said(one: &Trigger, mine: &[&Receipt], looked: Looked) -> Said {
    match &one.state {
        State::Disabled => return Said::Off,
        State::Done { .. } if !mine.iter().any(|line| line.stage.is_open()) => return Said::Done,
        State::Done { .. } => {}
        State::Paused { why: Pause::Manual, .. } => return Said::PausedByYou,
        State::Paused { why, .. } => return Said::Paused(*why),
        State::Enabled { .. } => {}
    }
    if mine.iter().any(|line| matches!(line.stage, Stage::Waiting | Stage::NeedsYou)) {
        return Said::WaitingForYou;
    }
    if mine.iter().any(|line| line.stage.is_open()) {
        return Said::Running;
    }
    if let Some(run) = mine.iter().rev().find(|line| line.is_run()) {
        match run.stage {
            Stage::Waiting | Stage::NeedsYou | Stage::Blocked | Stage::Unproven => return Said::WaitingForYou,
            Stage::Claimed | Stage::Running => return Said::Running,
            Stage::TimedOut => return Said::TimedOut,
            _ => {}
        }
    }
    let Some(last) = mine.last().copied() else {
        return if looked.looks > 0 && !looked.news { Said::NoChange } else { Said::Quiet };
    };
    match last.stage {
        Stage::Waiting | Stage::NeedsYou | Stage::Blocked | Stage::Unproven => Said::WaitingForYou,
        Stage::Claimed | Stage::Running => Said::Running,
        Stage::Skipped if last.skip == Some(Skip::Missed) => Said::Asleep,
        Stage::Skipped => match last.skip {
            Some(skip) => Said::Skipped(skip),
            None => Said::Quiet,
        },
        Stage::Offline => Said::Offline,
        Stage::TimedOut => Said::TimedOut,
        Stage::Failed => Said::Failed,
        Stage::Stopped | Stage::Interrupted => Said::Stopped,
        Stage::Finished => {
            if looked.looks > 0 && !looked.news && looked.at >= last.at {
                Said::NoChange
            } else {
                Said::Finished
            }
        }
    }
}
