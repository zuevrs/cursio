//! What a task needs of the rest of the program, as five narrow doors. The tasks decide WHEN something may happen and WHAT is written down about it; the doors are how it is asked, and each one
//! has a stand-in in the tests, so that the whole path of a task is exercised without an agent, an account or a network.
//!
//! - `Authority`: is this task covered by a grant? The default, `NoGrants`, covers nothing, so a task cannot be started until whoever owns the grants has put theirs in its place.
//! - `Starter`: start a Thread for a task, through the same door that a person's own start and a Manager's helper go through (never by typing into a terminal).
//! - `Finder`: look for a Thread by the key it was started with or by its id, to prove what became of a start that was not answered or of a Thread after a restart.
//! - `Spend`: has the folder's budget been spent?
//! - `Parent`: tell the conversation that handed the task out what became of it.
//!
//! All five are `Sync`, so that two presses at one moment in two threads can share one `Dispatcher` (which is what a double press is).

use super::id::OperationId;
use super::record::{Access, Caller, Kind, Link, Operation};
use std::path::Path;

/// What the owner of the grants says of a task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// A grant covers this very task (`Operation::digest` is what it is bound to). Only the id of the grant is kept in the task.
    Covered { grant: String },
    /// No grant covers it, and the words say what is missing.
    Refused(String),
}

/// Whoever owns the grants. A grant belongs to a person and to what they allowed: the tasks only ask, at the yes and again at every start, and never make one.
pub trait Authority: Sync {
    /// Whether a grant covers `task` as it stands now.
    fn check(&self, task: &Operation) -> Verdict;

    /// The start was made under `grant`: a grant that is good for one start (or for a number of them) is used up here, and not before.
    fn spent(&self, _task: &Operation, _grant: &str) {}
}

/// The authority that is in place until a real one is: nothing is covered, so nothing can be started.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoGrants;

impl Authority for NoGrants {
    fn check(&self, _task: &Operation) -> Verdict {
        Verdict::Refused("no grant lets an assistant hand work to another agent yet".to_string())
    }
}

/// What the conversation that handed a task out is told when the task is over.
#[derive(Clone, Copy, Debug)]
pub struct Notice<'a> {
    /// The conversation that is told: the one that handed the task out.
    pub to: &'a Caller,
    pub task: &'a OperationId,
    pub title: &'a str,
    /// What the notice is known by (`OperationId::report_key`): the door treats a second notice with the same key as the first.
    pub key: &'a str,
    pub kind: Kind,
    /// The Thread's own last words, bounded; `cut` says whether there was more.
    pub text: &'a str,
    pub cut: bool,
    /// Where the whole of it is: the Thread that did the work.
    pub link: &'a Link,
}

/// What the parent's side knows of a notice, when it is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// It has the notice under this key: this is what it acknowledged it with.
    Has { receipt: String },
    /// It was asked and has nothing under the key.
    Hasnt,
    /// It could not be asked.
    Unknown,
}

/// The way to the conversation that handed a task out. It puts the result where that conversation shows it, through the same door that any message to a Thread goes through: nothing is typed
/// into a terminal, and no model is asked to write it.
pub trait Parent: Sync {
    /// Tells the conversation, once for the key. The receipt is what its side acknowledged it with. A conversation that is closed or cannot be reached refuses for certain (`Failed::Nothing`),
    /// and the result is kept and told when it is open again.
    fn tell(&self, notice: &Notice<'_>) -> Result<String, Failed>;

    /// Whether the conversation has the notice with this key, so that a restart can prove a delivery whose answer was lost.
    fn shown(&self, _to: &Caller, _key: &str) -> Shown {
        Shown::Unknown
    }
}

/// The way to the parent that is in place until a real one is: nothing is delivered, so every result is kept and owed.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoParent;

impl Parent for NoParent {
    fn tell(&self, _notice: &Notice<'_>) -> Result<String, Failed> {
        Err(Failed::Nothing("no way to the conversation that handed the task out is in place yet".to_string()))
    }
}

/// What a start is told. The first message is the approved task itself. The working folder travels separately.
#[derive(Clone, Copy, Debug)]
pub struct StartRequest<'a> {
    pub id: &'a OperationId,
    /// What this try is known by (`OperationId::key`): the start door treats a second request with the same key as the first, and a look for the Thread by it (`Finder`) finds it.
    pub key: &'a str,
    pub host: &'a str,
    pub account: &'a str,
    pub agent: &'a str,
    pub model: Option<&'a str>,
    /// Where the Thread works: the project's folder for `Access::Read`, the Worktree that was made for the task for `Access::Edit`.
    pub folder: &'a Path,
    /// `Read` is a Thread that is not allowed to change files (the plan or read-only mode of its agent, at most); `Edit` may change files without asking, inside `folder`. Neither is ever
    /// given a way to merge, publish or push: that stays a person's step in review.
    pub access: Access,
    /// What the Thread is called.
    pub name: &'a str,
    pub first_message: &'a str,
}

/// A message for the Thread that a task already has.
#[derive(Clone, Copy, Debug)]
pub struct FollowUpRequest<'a> {
    pub id: &'a OperationId,
    /// What this message is known by (`OperationId::follow_key`): the door treats a second request with the same key as the first.
    pub key: &'a str,
    pub host: &'a str,
    pub account: &'a str,
    pub agent: &'a str,
    /// The Thread that gets it: the task's own, never a new one.
    pub native: &'a str,
    pub message: &'a str,
}

/// An answer for a question that a Thread asked, and that is still waiting in it.
#[derive(Clone, Copy, Debug)]
pub struct AnswerRequest<'a> {
    pub id: &'a OperationId,
    /// What this answer is known by (`OperationId::answer_key`): the door treats a second request with the same key as the first.
    pub key: &'a str,
    pub host: &'a str,
    pub account: &'a str,
    pub agent: &'a str,
    /// The Thread that asked, and no other.
    pub native: &'a str,
    /// The id the agent gave the request, exactly as it gave it: the door gives the answer to that request of that Thread, or refuses.
    pub request: &'a str,
    pub text: &'a str,
}

/// The end of the work of one Thread.
#[derive(Clone, Copy, Debug)]
pub struct StopRequest<'a> {
    pub id: &'a OperationId,
    /// What this try is known by (`OperationId::stop_key`).
    pub key: &'a str,
    pub host: &'a str,
    pub account: &'a str,
    pub agent: &'a str,
    /// The Thread whose work is stopped, and no other.
    pub native: &'a str,
}

/// A Thread that was started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    /// The Thread's own id, by the name the agent gave it: what a later look and a link open it by.
    pub native: String,
}

/// A start that did not give a Thread, and whether that is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    /// Nothing was started, for certain (a refusal at the door, an agent that is not installed): the task may be tried again when a person asks.
    Nothing(String),
    /// The request may have arrived and nothing came back (a connection that broke, a timeout): it cannot be told, so it is NOT sent again until a person says what became of it.
    Unknown(String),
}

/// A first turn with an image must never fall back to a text-only start.
/// Only the checked snapshot crosses the launch boundary.
#[derive(Clone, Copy)]
pub struct SelectedImage<'a> {
    pub attachment: &'a crate::assistant_grants::packet::Attachment,
    pub bytes: &'a [u8],
}

/// Starts Threads.
pub trait Starter: Sync {
    /// The Computer this starts Threads on, in the name that tasks keep (`Operation::host`): empty for this one.
    fn computer(&self) -> &str;

    /// Starts the Thread, once: it is made through the start door that a person's own start goes through, with `request.key` as the key that makes a repeat the same start.
    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed>;

    fn start_image(&self, _request: &StartRequest<'_>, _image: SelectedImage<'_>) -> Result<Started, Failed> {
        Err(Failed::Nothing(crate::assistant_grants::packet::NO_IMAGES.into()))
    }

    /// Sends a message to the Thread that exists, as its next message. A door that cannot do it refuses for certain, which is what it does until someone makes it.
    fn follow_up(&self, _request: &FollowUpRequest<'_>) -> Result<(), Failed> {
        Err(Failed::Nothing("this door does not send to a Thread that exists".to_string()))
    }

    /// Stops the work of one Thread: what it is doing now is cancelled, and the Thread, its history and its folder stay as they are. It never touches another Thread.
    fn stop(&self, _request: &StopRequest<'_>) -> Result<(), Failed> {
        Err(Failed::Nothing("this door does not stop a Thread".to_string()))
    }

    /// Gives the answer to the request of the Thread that is waiting for it, as that request's answer and not as a message. A request that the Thread does not wait for any more is refused for
    /// certain. A door that cannot do it refuses for certain, which is what it does until someone makes it.
    fn answer(&self, _request: &AnswerRequest<'_>) -> Result<(), Failed> {
        Err(Failed::Nothing("this door does not answer a Thread's question".to_string()))
    }
}

/// What to look a Thread up by. The key is what a start was made with and is the only way to a Thread whose id never came back; the id is what a Thread that was seen is found by.
#[derive(Clone, Copy, Debug)]
pub struct Lookup<'a> {
    pub id: &'a OperationId,
    pub key: Option<&'a str>,
    pub native: Option<&'a str>,
    pub host: &'a str,
    pub agent: &'a str,
    pub account: &'a str,
}

/// What a look found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// The Thread is there and is working or waiting for its next message.
    Live { native: String },
    /// The Thread is there and is at rest; `last` is its last words, when they are in hand.
    Resting { native: String, last: Option<String> },
    /// The Computer was asked and there is no such Thread. This is NOT proof that a start did not happen (a record can be late), and nothing treats it as such.
    Gone,
    /// The Computer could not be asked.
    Unknown,
}

/// Looks Threads up.
pub trait Finder: Sync {
    fn find(&self, lookup: &Lookup<'_>) -> Found;
}

/// The budget of the folder a task would work in.
pub trait Spend: Sync {
    /// Words that say the budget of `folder` is spent, or none while it is not.
    fn over(&self, folder: &Path) -> Option<String>;
}

/// No budget is looked at.
#[derive(Clone, Copy, Debug, Default)]
pub struct Unmetered;

impl Spend for Unmetered {
    fn over(&self, _folder: &Path) -> Option<String> {
        None
    }
}
