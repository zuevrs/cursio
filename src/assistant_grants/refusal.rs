//! Why a yes was not given, a start was not allowed or a rule was not made, in words that say what to do.
//!
//! Every refusal of this module is one of these, so that a window shows them all the same way and a script can match on them. A refusal names the thing that is the matter and never holds
//! what a task says or what an agent keeps: what reaches the log is the short `code`.

use super::packet::Unfit;
use super::record::Why;
use super::refs;
use crate::assistant_tasks::refusal::Refused as Tasks;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The disk said no: the words of `io_words::why`.
    Disk(String),
    /// What would be written is longer than this build reads back.
    TooBig,
    /// A newer build wrote the file: it is left as it is, and nothing is written over it.
    Newer(u64),
    /// The file could not be read, and could not be kept either.
    Unreadable(String),
    /// The system's generator of random numbers gave no id that was free.
    NoId,
    /// There is no room for another, and nothing that could be let go of.
    Full { what: &'static str, most: usize },
    /// Nothing was offered for this task here, so nobody was asked.
    NoGrant,
    /// There is no such rule.
    NoRule,
    /// The task is not waiting for a yes or a start: the words say where it is.
    NotWaiting(String),
    /// The preview waits for a yes.
    NotYet,
    Declined,
    /// It was given and taken back or no longer holds.
    Ended(Why),
    /// It ran out before it was used.
    Lapsed,
    /// Something was started under it already: a second start needs a yes of its own.
    Used,
    /// A start is being made under it right now.
    Starting,
    /// A start may have been made, and it cannot be told: nothing more is started until a person says what became of it.
    Uncertain,
    /// What is asked for is not what was said yes to: the words say which part.
    Changed(&'static str),
    /// The assistant was changed after the yes was given.
    Standing,
    /// A file that the task is told to read is not the one that was shown.
    Target { path: String, why: refs::Why },
    /// Nothing can hold the work to its project and its tools, so none is handed over.
    NotHeld(String),
    /// The preview could not be made.
    Unfit(Unfit),
    /// The tasks said no.
    Task(Tasks),
    /// A task that changes files cannot be given a Worktree of its own: it is not handed over in the working folder instead. Work that only reads may still be.
    Isolation { words: String, read_only: bool },
    /// A rule cannot be made, or a request is wider than the rule that was looked at: it asks again.
    Rule(&'static str),
    /// The rules of the assistants said no (the words say which).
    People(String),
}

impl Refused {
    /// A short code that is kept in the log in place of words.
    pub fn code(&self) -> &'static str {
        match self {
            Refused::Disk(_) => "disk",
            Refused::TooBig => "too-big",
            Refused::Newer(_) => "newer-file",
            Refused::Unreadable(_) => "unreadable-file",
            Refused::NoId => "no-id",
            Refused::Full { .. } => "full",
            Refused::NoGrant => "no-grant",
            Refused::NoRule => "no-rule",
            Refused::NotWaiting(_) => "not-waiting",
            Refused::NotYet => "not-yet",
            Refused::Declined => "declined",
            Refused::Ended(why) => why.code(),
            Refused::Lapsed => "lapsed",
            Refused::Used => "used",
            Refused::Starting => "starting",
            Refused::Uncertain => "uncertain",
            Refused::Changed(_) => "changed",
            Refused::Standing => "owner-changed",
            Refused::Target { why, .. } => why.code(),
            Refused::NotHeld(_) => "not-held",
            Refused::Unfit(_) => "unfit",
            Refused::Task(_) => "task",
            Refused::Isolation { .. } => "isolation",
            Refused::Rule(_) => "rule",
            Refused::People(_) => "people",
        }
    }
}

impl From<Unfit> for Refused {
    fn from(unfit: Unfit) -> Refused {
        Refused::Unfit(unfit)
    }
}

impl From<Tasks> for Refused {
    fn from(refused: Tasks) -> Refused {
        Refused::Task(refused)
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Disk(why) => write!(out, "the file of the yes's could not be written: {why}"),
            Refused::TooBig => out.write_str("the file of the yes's would be too big to read back: let go of some that ended"),
            Refused::Newer(version) => write!(out, "a newer version of Cursio kept the yes's (file version {version}): they are left as they are until it is back"),
            Refused::Unreadable(why) => write!(out, "the file of the yes's could not be read, and could not be kept either ({why}): nothing is written over it"),
            Refused::NoId => out.write_str("no id could be made: the system's random numbers are not there"),
            Refused::Full { what, most } => write!(out, "there are {most} {what} already and none of them can be let go of yet"),
            Refused::NoGrant => out.write_str("nothing was offered for this task, so nobody was asked: ask for it again"),
            Refused::NoRule => out.write_str("there is no such rule"),
            Refused::NotWaiting(place) => write!(out, "the task is {place}: no yes is asked for it now"),
            Refused::NotYet => out.write_str("this task waits for a yes: look at what it would be given and say yes to it"),
            Refused::Declined => out.write_str("the yes to this task was refused: ask for it again to be asked again"),
            Refused::Ended(why) => write!(out, "the yes to this task ended: {}", why.words()),
            Refused::Lapsed => out.write_str("the yes to this task ran out before anything was started: ask for it again"),
            Refused::Used => out.write_str("something was started under this yes already, and a yes is for one start: ask for another task to be given another"),
            Refused::Starting => out.write_str("a start is being made under this yes right now"),
            Refused::Uncertain => out.write_str("it cannot be told whether a start was made under this yes, so none is made again until you say what became of it"),
            Refused::Changed(part) => write!(out, "what is asked is not what was said yes to: {part} is different. Look at it again and say yes to what it is now"),
            Refused::Standing => out.write_str("the assistant was changed after the yes was given (its role, agent, model, Computer or projects): look at the task again and say yes to it as it is now"),
            Refused::Target { path, why } => write!(out, "the file `{path}` is not the one that was shown: {}", why.words()),
            Refused::NotHeld(why) => write!(out, "nothing holds this work to its project and its tools, so it is not handed over: {why}"),
            Refused::Unfit(unfit) => write!(out, "the task cannot be handed over as it is: {unfit}"),
            Refused::Task(refused) => write!(out, "{refused}"),
            Refused::Isolation { words, read_only: true } => write!(out, "{words}. Work that only reads can still be handed over"),
            Refused::Isolation { words, read_only: false } => out.write_str(words),
            Refused::Rule(words) => out.write_str(words),
            Refused::People(words) => out.write_str(words),
        }
    }
}
