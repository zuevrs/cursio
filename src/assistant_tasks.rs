//! The work that an assistant hands to another agent, kept as a task of its own: what it is, who handed it out, which Thread it was handed out from, which Thread does it, and where it stands.
//!
//! A task is a row of data and a few rules. It does not run anything itself: the Thread that does the work is started by whatever is given as the `Starter` (`ports`), through the same door that
//! every Thread is started by, with the brief as the first message and a key that makes a start that is made twice one Thread; nothing is typed into a terminal and no model is asked for a word
//! (`dispatch`). What is here decides what a task IS and what may be done to it; the window, the grants that say yes, the Automations that hand work out and the assistant's own Thread ask this
//! module and decide none of that themselves.
//!
//! ## What is kept, and what never is
//!
//! One file for the person (`file`), versioned, bounded and written whole or not at all, and every change is made under the one turn that two windows take (`store`). It holds the brief, who
//! is answerable, where the task runs and as which account, the id of the Thread that does it, the questions it asked and the few words that the parent was told. It holds no token, no login and no
//! history of a Thread: the Thread keeps its own.
//!
//! ## The shape of it
//!
//! - `id`: the id of a task, random and never made of what the task says.
//! - `phase`: the seven places a task can be in, the table of moves between them, how a task ended and why it stopped.
//! - `record`: the data of a task, and `Basis`, the part of it that a yes is bound to.
//! - `file`, `book`, `store`: where it lies, one read of it in memory with the rules of every change, and the handle that reads it and changes it under the turn.
//! - `limits`: how deep, how many in an hour, how many at once, and how many may wait for a yes.
//! - `life`: written down, said yes to, claimed for a start, and what the start came to.
//! - `propose`: turning a request into a task, after the assistant's own rules (`assistants::permit`) have been asked.
//! - `ports`: the five doors that a task goes through (grants, starting a Thread, looking for one, the budget, telling the parent), each with a deny-all or no-op default, so that nothing can be
//!   started until whoever owns the grants has put theirs in its place.
//! - `dispatch`: saying yes and starting, in one order: every rule is asked, one try is claimed, a Worktree is made where files change, the rules are asked again, then the Thread is started.
//! - `brief`, `recover`, `restore`: the first message of the Thread, what a person says of a start that could not be proven, and what is done with the tasks when Cursio starts again.
//! - `follow`, `steer`: a message to the Thread that a task already has (never a second Thread), and stopping the work of one task and no other.
//! - `deliver`, `report`: what the Thread said when it was done, kept bounded as it said it (no model writes a second summary) with the way to the rest, and told to the conversation that handed the
//!   task out exactly once: marked before it is told, acknowledged in the file, and kept and told again when the conversation was closed.
//! - `ask`, `answer`: a question that a task's Thread asks is kept under the exact id of the request and shown to the conversation that handed the task out; an answer reaches that request or is
//!   refused (late, expired, taken back, for another Thread). A request for access is never answered here: a person approves it in the Thread that asked.
//! - `hand`: one door for work that is handed out, whoever asks (a press, or an Automation's run): the same rules for both, and it goes on by itself only where a grant covers the task already.
//! - `refusal`: why a task was not written down or not started, in words that say what to do.
//! - `evidence`: what a task changed and which checks were seen to end, tied to the task and kept apart from what the assistant says of it.
//!
//! ## Who asks what
//!
//! - The owner of the grants (`assistant_grants`) puts its `Authority` in the place of `NoGrants`: `check` is asked at the yes and again at every start, with the task as it stands (`Operation::digest`
//!   is what a grant is bound to, and `Preview::is_the_task` asks the same part by part), and `spent` once a start was made.
//! - The window, or the session server, makes ONE `Dispatcher` for a run of Cursio (`id::run_token`) with its own `Starter`, `Finder`, `Spend` and `Parent`. It calls `restore` and `deliver_owed` when
//!   it starts and `deliver_owed` again whenever a conversation opens, says each end of a Thread once (`finished`) and each question once (`asked`), and reads with `Tasks::read` (`Book::of_thread`,
//!   `questions_for`, `all`, `unread`, `found`), which writes nothing. It never answers a request for access.
//! - An Automation hands work out through `hand_out` with `Origin::Scheduled`: the caps and rules are a person's press's, and a run that is delivered twice is one task.
//! - What a person says of something that could not be proven goes to `reconcile`, `settle_follow`, `settle_answer`, `settle_delivery`, `drop_delivery` or `give_up`: nothing here is tried again on a
//!   guess.

pub mod answer;
pub mod ask;
pub mod book;
mod brief;
pub(crate) mod checkout;
pub mod deliver;
pub mod dispatch;
pub mod evidence;
pub mod file;
pub mod follow;
#[cfg(any(test, not(feature = "gui")))]
pub mod hand;
pub mod id;
pub mod life;
pub mod limits;
pub mod phase;
pub mod ports;
pub mod propose;
pub mod recover;
pub mod record;
pub mod refusal;
pub mod replaced;
pub mod report;
pub mod restore;
pub mod steer;
pub mod store;

#[cfg(test)]
mod ask_tests;
#[cfg(test)]
mod compat_tests;
#[cfg(test)]
mod dispatch_tests;
#[cfg(test)]
mod fakes;
#[cfg(test)]
mod fanout_tests;
#[cfg(test)]
mod file_tests;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod follow_tests;
#[cfg(test)]
mod isolation_tests;
#[cfg(test)]
mod life_tests;
#[cfg(test)]
mod origin_tests;
#[cfg(test)]
mod parallel_tests;
#[cfg(test)]
mod phase_tests;
#[cfg(test)]
mod place_spelling_tests;
#[cfg(test)]
mod propose_tests;
#[cfg(test)]
mod record_tests;
#[cfg(test)]
mod report_tests;
#[cfg(test)]
mod restore_tests;
#[cfg(test)]
mod scenario_tests;
#[cfg(test)]
mod state_tests;
#[cfg(test)]
mod stop_tests;

use id::OperationId;
use limits::Limit;
use phase::Phase;

/// The most tasks in the file, ended ones too. A new one lets go of the oldest task that is over and has nothing more owed for it; where there is none, it is not written (`Fault::Full`).
pub const MOST_OPERATIONS: usize = 160;
/// The most rows that could not be read that are kept as they were found.
pub const MOST_UNREAD: usize = 32;
/// The most bytes of a note that is kept with a task.
pub const MOST_NOTE: usize = 300;

/// Words that are one line and of the size of a name or a role, or why they cannot be kept (`assistants::names::line`).
pub(crate) fn line(raw: &str, what: &'static str, may_be_empty: bool) -> Result<String, Fault> {
    crate::assistants::names::line(raw, what, may_be_empty).map_err(|fault| Fault::Text(fault.to_string()))
}

/// Words made into one line of single spaces, no longer than `MOST_NOTE` bytes. A note is never a reason to refuse, so this cuts and does not fail.
pub(crate) fn one_line(words: &str) -> String {
    let plain: String = words.chars().map(|one| if one.is_control() { ' ' } else { one }).collect();
    let joined = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::graphemes::head_bytes(&joined, MOST_NOTE).to_string()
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
    /// No task has this id: it was let go of, or the id is of another file.
    Unknown(OperationId),
    /// The key of a press that made a task came again with another task: nothing is added, and it is the first one's id.
    PressReused(OperationId),
    /// The task is in a place where this cannot be done.
    Phase { id: OperationId, phase: Phase, doing: &'static str },
    /// A try to start the task is marked already: `here` says whether this run of Cursio is the one making it.
    Starting { here: bool },
    /// What the change is about has to follow a claim for a start, and there was none.
    NotClaimed(OperationId),
    /// The Thread that was said to be the task's is the very Thread that handed the task out.
    OwnThread,
    /// The Thread that was said to be the task's is another task's.
    ChildTaken,
    /// A cap on what may be handed out.
    Limit(Limit),
    /// A person said what became of a task, and that is not a thing that can have become of it in the place it is in (the words say which).
    Choice(&'static str),
    /// The result of the task's last round was not delivered yet, so the task is not taken up again.
    #[cfg(any(test, not(feature = "gui")))]
    Owed(OperationId),
    /// A follow-up message is being sent right now by this run (`here`), or was when Cursio last stopped.
    #[cfg(any(test, not(feature = "gui")))]
    Following { here: bool },
    /// A follow-up with this press may or may not have arrived.
    #[cfg(any(test, not(feature = "gui")))]
    FollowUnproven,
    /// A stop of the task is being made right now.
    StopBusy,
    /// The Worktree is the Worktree of another task.
    PlaceTaken,
    /// The task has no question with that request id.
    NoQuestion,
    /// The answer is for an older question that had the same request id: the agent used the id again.
    #[cfg(any(test, not(feature = "gui")))]
    StaleQuestion,
    /// The question is not open any more (the words say why).
    #[cfg(any(test, not(feature = "gui")))]
    QuestionClosed(&'static str),
    /// A request for access is approved by a person in the Thread that asked, and is never answered through the tasks.
    #[cfg(any(test, not(feature = "gui")))]
    AccessAsk,
    /// An answer is being sent right now by this run (`here`), or was when Cursio last stopped.
    #[cfg(any(test, not(feature = "gui")))]
    Answering { here: bool },
    /// It cannot be told whether an answer to this question arrived.
    #[cfg(any(test, not(feature = "gui")))]
    AnswerUnproven,
    /// The result is being told to the parent right now by this run (`here`), or was when Cursio last stopped.
    Delivering { here: bool },
    /// It cannot be told whether the parent has the result.
    DeliveryUnproven,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Disk(why) => write!(out, "the tasks could not be saved: {why}"),
            Fault::TooBig => out.write_str("the tasks hold more than Cursio keeps: let some that are over go first"),
            Fault::Newer(version) => write!(out, "the tasks were saved by a newer Cursio (file version {version}); they are left as they are until that Cursio is back"),
            Fault::Unreadable(why) => write!(out, "the file of the tasks could not be read: {why}"),
            Fault::Text(words) => out.write_str(words),
            Fault::Full { what, most } => write!(out, "there are as many {what} as Cursio keeps ({most}): wait for some to end"),
            Fault::NoId => out.write_str("a new task could not be told from the others on this computer"),
            Fault::Unknown(_) => out.write_str("there is no such task: it may have been let go of"),
            Fault::PressReused(_) => out.write_str("that press already made another task: press again for this one"),
            Fault::Phase { phase, doing, .. } => write!(out, "the task is {}: it cannot be {doing} now", phase.words()),
            Fault::Starting { here: true } => out.write_str("the task is being started right now"),
            Fault::Starting { here: false } => out.write_str("the task was being started when Cursio last stopped: say what became of it before anything is started again"),
            Fault::NotClaimed(_) => out.write_str("the task has not been claimed for a start"),
            Fault::OwnThread => out.write_str("the task cannot be done in the Thread that handed it out"),
            Fault::ChildTaken => out.write_str("that Thread is the Thread of another task"),
            Fault::Limit(limit) => std::fmt::Display::fmt(limit, out),
            Fault::Choice(words) => out.write_str(words),
            #[cfg(any(test, not(feature = "gui")))]
            Fault::Owed(_) => out.write_str("the result of the task's last round was not delivered yet: deliver it before the task is taken up again"),
            #[cfg(any(test, not(feature = "gui")))]
            Fault::Following { here: true } => out.write_str("a follow-up is being sent right now"),
            #[cfg(any(test, not(feature = "gui")))]
            Fault::Following { here: false } => out.write_str("a follow-up was being sent when Cursio last stopped: say what became of it before another is sent"),
            #[cfg(any(test, not(feature = "gui")))]
            Fault::FollowUnproven => out.write_str("it cannot be told whether the follow-up with this press arrived: say what became of it before it is sent again"),
            Fault::StopBusy => out.write_str("the task is being stopped right now"),
            Fault::PlaceTaken => out.write_str("that Worktree is the Worktree of another task"),
            Fault::NoQuestion => out.write_str("the task asked no such question"),
            #[cfg(any(test, not(feature = "gui")))]
            Fault::StaleQuestion => out.write_str("that question was asked again since: answer the newer one"),
            #[cfg(any(test, not(feature = "gui")))]
            Fault::QuestionClosed(why) => write!(out, "that question is not open any more: {why}"),
            #[cfg(any(test, not(feature = "gui")))]
            Fault::AccessAsk => out.write_str("this asks for access: a person approves it in the Thread that asked, and it is not answered here"),
            #[cfg(any(test, not(feature = "gui")))]
            Fault::Answering { here: true } => out.write_str("an answer is being sent right now"),
            #[cfg(any(test, not(feature = "gui")))]
            Fault::Answering { here: false } => out.write_str("an answer was being sent when Cursio last stopped: say what became of it before another is sent"),
            #[cfg(any(test, not(feature = "gui")))]
            Fault::AnswerUnproven => out.write_str("it cannot be told whether the answer to this question arrived: say what became of it before it is sent again"),
            Fault::Delivering { here: true } => out.write_str("the result is being told to the conversation right now"),
            Fault::Delivering { here: false } => out.write_str("the result was being told when Cursio last stopped: say what became of it before it is told again"),
            Fault::DeliveryUnproven => out.write_str("it cannot be told whether the conversation has the result: say what became of it before it is told again"),
        }
    }
}
