//! What a person is shown about a trigger before they try it by hand or switch it on, and for as long as it stays on: who would do the work and where, with what rights, what it waits for and when, what
//! is looked at WITHOUT a model, and whether anything that costs a request may start.
//!
//! It is made of the trigger, the book and what the door says of the agent NOW, and of nothing else. It writes nothing, asks no model and starts nothing, so opening it costs nothing and shows what is
//! true at this moment: an agent that was signed out an hour ago is in it as the reason nothing can start, not as the agent the trigger was made for.
//!
//! Four things that are easily taken for one are kept apart: what is LOOKED AT (the clock, the content of files, news from GitHub: local, free, always), what is LEFT (an event that fails a check,
//! which asks no model), what is RUN (an event that passed every check, which may cost a request) and what that COSTS (what the agent said, which is not a number of runs). A limit counts runs
//! (`Usage`); spend counts what was reported (`status::Cost`).

use super::book::Book;
use super::door::Barred;
use super::event::{self, Source};
use super::limits::{self, Active, Caps, Held, Usage};
use super::make::zone_of;
use super::record::{Pause, Stand, State, Trigger};
use super::watch::LOOK_EVERY;
use crate::assistant_tasks::record::{Access, Caller};
use crate::gitops::PrEvent;
use crate::zone::Zone;

/// How many of the next moments of a time are shown.
pub const NEXT_SHOWN: usize = 3;

/// Who would do the work, as the door says now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    /// This agent and model, as this account, on this Computer, in this folder of this Project: asked of what is in hand, writing nothing.
    Ready(Stand),
    /// Nobody could do it now, and why.
    Cannot(Barred),
}

/// What it waits for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waits {
    /// A time, told in `zone` (`own` is whether the trigger names the zone itself; where it does not it is this computer's): the next moments, a few of them, fewer where fewer are left. A moment that is
    /// past is due now.
    Times { zone: Zone, own: bool, next: Vec<i64> },
    /// A change of the files that the glob names, looked at about every `every` seconds while Cursio runs and counted once they have stayed as they are for `debounce` seconds.
    Files { glob: String, every: i64, debounce: i64 },
    /// News of pull requests of the Project's repository on GitHub.
    News { event: PrEvent },
    /// What it says cannot be read: the words say why.
    Unreadable(String),
}

impl Waits {
    /// What it waits for, in a sentence.
    pub fn words(&self) -> String {
        match self {
            Waits::Times { zone, next, .. } => match next.first() {
                Some(at) => format!("next at {}", zone.show(*at)),
                None => "no moment is left".to_string(),
            },
            Waits::Files { glob, every, debounce } => {
                format!("a change of the files {glob}, looked at about every {every} s while Cursio is open and counted once they stay as they are for {debounce} s")
            }
            Waits::News { event } => format!("news on GitHub: {}", event.word()),
            Waits::Unreadable(why) => why.clone(),
        }
    }
}

/// What comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum First {
    /// It was not tried as it is now: a trial by hand comes first, a Thread that the person sees, by this agent in this folder. Nothing runs by itself before they have seen it and said yes.
    Trial,
    /// It was tried as it is. Switching it on arms it, and the first thing that runs by itself is what it waits for.
    SwitchOn,
    /// It is on already.
    Running,
    /// It is paused, for this reason: resuming puts it back on for what it would run as now.
    Paused(Pause),
    /// It is over.
    Over,
}

/// A check that is made without a model, before anything is asked of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// A time is arithmetic on the clock, and a moment is handled once, a computer that slept makes one line and no catch-up.
    Clock,
    /// The files that the glob names are compared by their content with the last look: the same content is no change.
    Content,
    /// A pull request that was heard a moment ago is the same news.
    News,
    /// Whatever would run is what it was switched on for: the same assistant, folder, agent and account.
    Same,
    /// Nothing starts while the last run is going or waits for a yes.
    LastRun,
    /// The day's runs and the runs at once are within the trigger's, the assistant's and the person's limits.
    Limits,
}

impl Check {
    pub fn words(self) -> &'static str {
        match self {
            Check::Clock => "the clock: a moment is handled once, and a sleeping computer makes one line and no catch-up",
            Check::Content => "the content of the files: the same content is no change",
            Check::News => "the news: a pull request heard a moment ago is the same news",
            Check::Same => "that the assistant, the folder, the agent and the account are what it was switched on for",
            Check::LastRun => "that the last run is over and waits for no yes",
            Check::Limits => "that the day's runs and the runs at once are within the limits",
        }
    }
}

/// What holds a run that a person asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Nobody can do the work now.
    Cannot(Barred),
    /// A limit or a run that is not over.
    Held(Held),
}

impl Stop {
    pub fn words(&self) -> String {
        match self {
            Stop::Cannot(barred) => barred.words().to_string(),
            Stop::Held(held) => held.words(),
        }
    }
}

/// Whether anything may start by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByItself {
    /// Not while it is switched off, paused or over (this is what its state says): only a run that a person asks for.
    Never(&'static str),
    /// Only for an event that passed every check, and no more a day than its limits say.
    AfterChecks,
}

/// Whether a request that costs may start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Charge {
    /// A run that the person asks for (the trial, or one check now): whether it would start now or what holds it. It counts in every limit like any other run, and goes through the same checks of who may do
    /// the work and what a grant covers; where no grant covers it the task waits for a yes and nothing runs.
    pub by_hand: Result<(), Stop>,
    pub by_itself: ByItself,
}

/// All of it, for one trigger.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub name: String,
    /// The folder of the Project that it works in, as the system says it.
    pub folder: String,
    /// What the work may do to the Project's files: it reads, or it changes files in a Worktree of its own.
    pub access: Access,
    pub who: Who,
    /// What of `who` is not what the trigger was switched on for (the Computer, the account, the agent or model, the folder), none where it is the same or it was never switched on. A run that is not what a
    /// person said yes to does not start: the trigger pauses, and putting it back on takes it as it is.
    pub differs: Option<&'static str>,
    pub waits: Waits,
    pub first: First,
    /// What is looked at without a model, in the order it is looked at.
    pub checks: Vec<Check>,
    pub charge: Charge,
    /// How much of each limit is used: a count of runs, and never what they cost.
    pub usage: Usage,
    /// The Thread that it was made in, and that every result is owed to.
    pub made_in: Caller,
}

fn waits_of(one: &Trigger, now: i64) -> Waits {
    match Source::parse(&one.when) {
        Ok(Source::Time(spec)) => {
            let zone = match zone_of(one.tz.as_deref()) {
                Ok(zone) => zone,
                Err(fault) => return Waits::Unreadable(fault.to_string()),
            };
            let handled = match one.state {
                State::Enabled { since } => super::driver::clock::boundary(since, one.cursor.handled),
                // Resume and enable keep a consumed tick even after rollback.
                _ => super::driver::clock::boundary(now, one.cursor.handled),
            };
            let first = event::next_due(&spec, &zone, handled, now);
            let mut next: Vec<i64> = first.into_iter().collect();
            if let Some(first) = first {
                // Keep interval previews on the original phase even if the driver has yet to wake.
                let mut after = match spec {
                    crate::schedule::Spec::Every(_) => event::moment(&spec, &zone, handled, now).map_or(first, |moment| moment.due),
                    _ => first.max(now),
                };
                while next.len() < NEXT_SHOWN {
                    let Some(at) = event::next_due(&spec, &zone, after, now) else { break };
                    next.push(at);
                    after = at;
                }
            }
            Waits::Times { own: one.tz.is_some(), zone, next }
        }
        Ok(Source::Files { glob, debounce }) => Waits::Files { glob, every: LOOK_EVERY, debounce },
        Ok(Source::Github(event)) => Waits::News { event },
        Err(fault) => Waits::Unreadable(fault.to_string()),
    }
}

fn first_of(book: &Book, one: &Trigger) -> First {
    match &one.state {
        State::Disabled if book.has_trial(one) => First::SwitchOn,
        State::Disabled => First::Trial,
        State::Enabled { .. } => First::Running,
        State::Paused { why, .. } => First::Paused(*why),
        State::Done { .. } => First::Over,
    }
}

fn checks_of(waits: &Waits) -> Vec<Check> {
    let first = match waits {
        Waits::Times { .. } => Some(Check::Clock),
        Waits::Files { .. } => Some(Check::Content),
        Waits::News { .. } => Some(Check::News),
        Waits::Unreadable(_) => None,
    };
    first.into_iter().chain([Check::Same, Check::LastRun, Check::Limits]).collect()
}

impl Preview {
    /// What to show of `one` at the moment `now`. `who` is what the door said of it just now, `active` and `caps` are what the limits are counted against.
    pub fn of(book: &Book, one: &Trigger, who: Result<Stand, Barred>, active: &Active, caps: &Caps, now: i64) -> Preview {
        let by_hand = match &who {
            Err(barred) => Err(Stop::Cannot(barred.clone())),
            Ok(_) => limits::check(book, one, active, caps, now).map_err(Stop::Held),
        };
        let by_itself = match &one.state {
            State::Enabled { .. } => ByItself::AfterChecks,
            other => ByItself::Never(other.words()),
        };
        let waits = waits_of(one, now);
        let differs = match (&one.approved, &who) {
            (Some(was), Ok(stand)) => was.differs(stand),
            _ => None,
        };
        Preview {
            name: one.name.clone(),
            folder: one.folder.clone(),
            access: one.access,
            differs,
            who: match who {
                Ok(stand) => Who::Ready(stand),
                Err(barred) => Who::Cannot(barred),
            },
            checks: checks_of(&waits),
            waits,
            first: first_of(book, one),
            charge: Charge { by_hand, by_itself },
            usage: limits::usage(book, one, active, caps, now),
            made_in: one.source.clone(),
        }
    }
}
