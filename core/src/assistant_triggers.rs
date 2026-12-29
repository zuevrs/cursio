//! The background work of an assistant: what wakes it, what is asked locally before any model is, and what is kept of each time it was woken.
//!
//! A trigger is an assistant's standing assignment: a brief, a project, and one thing that wakes it (a time with its zone, a change of files in the project, or a pull request on GitHub). It is made
//! SWITCHED OFF. Nothing is looked at, no timer is armed and no model is called for it until a person has tried it once by hand (`Driver::run_now`, which shows its effect as a Thread) and then
//! said yes to switching it on (`Driver::enable`): a trial is of one definition, and a changed definition is tried again.
//!
//! ## What costs a request, and what never does
//!
//! A model is asked only for an event that passed every local check, in this order, each one in the file under the turn that two windows take (`store`), so that two workers at one moment cannot both pass:
//! the trigger is on; the event is not one that was handled (`claim`: a due moment is only ever handled once, a content fingerprint that is the one already claimed is no change, a pull request that was
//! heard a moment ago is the same news); nothing of the trigger is still going or waiting for a yes; the day's runs and the runs at once are within the trigger's own limit, the assistant's and the
//! person's (counted across its helpers and the Threads they started, `limits`); and the assistant, folder, account and agent are still what the person switched it on for (`door`). An event that fails
//! one of these writes a line that says why (or nothing, where it is the same line again) and wakes nothing.
//!
//! - `event`: what a trigger waits for, parsed from the words of an Automation (a time, files, a pull request; never another agent's turn, which would chain runs), and the moments of a time, with what
//!   a computer that slept or a clock that was put back does to them.
//! - `watch`: looking at files without a model: the files of a project that a glob names, bounded in how many and how long it takes, never outside the project, a change told by content.
//! - `claim`: the one change that takes a place for a run and records it, whole or not at all.
//! - `landing`, `settle`: what a start came to, and what the task layer says of the Thread afterwards; three failures of the run's own pause the trigger, a sleeping computer or a lost network never do.
//! - `notice`, `status`: what is told to a person (only what asks something of them, or is a result, once), and what a screen shows of each trigger.
//! - `preview`, `history`: what a person is shown before a trigger is tried or switched on (who does the work and where, with what rights, what it waits for, what is looked at without a model and whether a
//!   request that costs may start), and the rows of what became of each wake and each task, made from the receipts and tasks that are kept and stored nowhere else (`assistant_memory::history`).
//! - `driver`: the adapter that a scheduler thread, a feed of pull requests and a window call. It starts no thread of its own.
//! - `door`: the one way to a run, through the same grant-checked task dispatcher that every other task of an assistant goes through. Where no grant covers a run, the task waits for a yes.
//!
//! ## What a window or a scheduler calls
//!
//! Everything is on `Triggers` and `Driver`, and a screen may rely on these names, on the shapes of `Status` (what a trigger waits for, when it is next due, how it stands in one word, its last receipts,
//! the counts of runs and skips, and what the runs cost where the agent said), `Notice` and `Woke`, and on the keys of the file (`record`). `Triggers::make` makes a trigger, switched off; `Driver::run_now`
//! tries it or checks now; `enable`, `disable`, `pause` and `resume` are a person's words; `statuses` and `notices` are what is shown and what is told. A scheduler calls `step`, and a feed of pull requests
//! calls `github`; a restart needs nothing else.

pub mod active;
pub mod book;
pub mod claim;
pub mod door;
pub mod driver;
pub mod event;
pub mod file;
pub mod gate;
pub mod gate_probes;
pub mod history;
pub mod landing;
pub mod limits;
pub mod make;
pub mod notice;
pub mod patrol;
pub mod preview;
pub mod provider;
pub mod record;
pub mod settle;
pub mod status;
pub mod store;
pub mod watch;

#[cfg(test)]
mod changed_tests;
#[cfg(test)]
mod claim_tests;
#[cfg(test)]
mod create_tests;
#[cfg(test)]
mod event_tests;
#[cfg(test)]
mod files_flow_tests;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod lifecycle_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod recipient_tests;
#[cfg(test)]
mod restart_tests;
#[cfg(test)]
mod settle_tests;
#[cfg(test)]
mod specialist_tests;
#[cfg(test)]
mod status_tests;
#[cfg(test)]
mod watch_tests;
#[cfg(all(test, windows))]
mod watch_windows_tests;

use record::TriggerId;

/// The most triggers in the file.
pub const MOST_TRIGGERS: usize = 64;
/// The most triggers of one assistant.
pub const MOST_PER_ASSISTANT: usize = 12;
/// The most receipts in the file, the ones of runs that are over and the lines of skips alike. A new one lets go of the oldest that nothing waits on.
pub const MOST_RECEIPTS: usize = 400;
/// The most rows that could not be read that are kept as they were found.
pub const MOST_UNREAD: usize = 32;
/// The most bytes of a brief. The task layer keeps 16 KiB for a brief; what is left is room for the line that tells what happened on GitHub.
pub const MOST_BRIEF: usize = 12 * 1024;
/// Seconds in a day, the length of the window that the day's runs are counted in.
pub const DAY: i64 = 86_400;

/// Words made into one line of single spaces, cut to what the task layer keeps of a note. A note is never a reason to refuse, so this cuts and does not fail.
pub fn one_line(words: &str) -> String {
    crate::assistant_tasks::one_line(words)
}

/// Why a change was not made, or what could not be read. It says plainly what to do where there is something to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The disk said no: the words of `io_words::why`.
    Disk(String),
    /// What would be written is longer than this build reads back.
    TooBig,
    /// A newer build wrote the file (this is its version): it is left as it is until that build is back.
    Newer(u64),
    /// The file could not be read and could not be kept beside itself either (the words say why): nothing is written over it.
    Unreadable(String),
    /// Words that cannot be kept; the sentence says which and why.
    Text(String),
    /// There are as many of these as are kept.
    Full { what: &'static str, most: usize },
    /// The system's generator of random numbers gave only ids that are taken: nothing can be made on it.
    NoId,
    /// No trigger has this id: it was deleted, or the id is of another file.
    Unknown(TriggerId),
    /// The trigger was changed after the caller read it: this is its revision now.
    Stale { revision: u64 },
    /// The trigger is in a state where this cannot be done.
    State { id: TriggerId, doing: &'static str, state: &'static str },
    /// It was never tried in its present form: a trial shows what a run does, and only then is it switched on.
    NotTrialled,
    /// A kind of wake that assistants are not given (the words say why).
    Unsupported(&'static str),
    /// A run of the trigger is going or waiting for a yes.
    Busy,
    /// The Thread that asked is the Thread of a task: a task makes no triggers of its own.
    Recursion,
    /// What the assistant, its folder, its agent or its account allow, said in the words of whoever refused.
    Scope(String),
}

impl std::fmt::Display for Fault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Disk(why) => write!(out, "the triggers could not be saved: {why}"),
            Fault::TooBig => out.write_str("the triggers hold more than Cursio keeps: delete some first"),
            Fault::Newer(version) => write!(out, "the triggers were saved by a newer Cursio (file version {version}); they are left as they are until that Cursio is back"),
            Fault::Unreadable(why) => write!(out, "the file of the triggers could not be read: {why}"),
            Fault::Text(words) => out.write_str(words),
            Fault::Full { what, most } => write!(out, "there are as many {what} as Cursio keeps ({most}): delete some first"),
            Fault::NoId => out.write_str("a new trigger could not be told from the others on this computer"),
            Fault::Unknown(_) => out.write_str("there is no such trigger: it may have been deleted"),
            Fault::Stale { .. } => out.write_str("the trigger was changed since it was opened: open it again"),
            Fault::State { doing, state, .. } => write!(out, "the trigger is {state}: it cannot be {doing} now"),
            Fault::NotTrialled => out.write_str("this trigger was not tried as it is now: run it once by hand and look at what it did, then switch it on"),
            Fault::Unsupported(words) => out.write_str(words),
            Fault::Busy => out.write_str("a run of this trigger is going or waiting for a yes"),
            Fault::Recursion => out.write_str("a task's own Thread makes no triggers: ask the assistant that gave it the task"),
            Fault::Scope(words) => out.write_str(words),
        }
    }
}

impl From<crate::assistant_tasks::Fault> for Fault {
    fn from(fault: crate::assistant_tasks::Fault) -> Fault {
        Fault::Scope(fault.to_string())
    }
}

#[cfg(test)]
mod active_tests;
