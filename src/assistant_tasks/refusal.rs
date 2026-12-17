//! Why a task was not written down, or not started, in words that say what to do.
//!
//! Every refusal is one of these, so that a window shows them all the same way and a script can match on them. Nothing in a refusal is a secret: it names the thing that is the matter and
//! never what an agent keeps.

use super::Fault;
use crate::assistants::permit::Refused as Barred;
use std::fmt;

/// Why a use of the tasks was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The assistant, its folder, its agent or its account is not fit for this work now (`assistants::permit` says which).
    Assistant(Barred),
    /// The Thread that the task is handed out from is the conversation of another assistant, not the one that the task is for.
    ForeignThread,
    /// The task, or what it is kept in, is not in a state for this (`Fault` says).
    Fault(Fault),
    /// The agent is signed in as another account than the one the task was said yes to.
    Account { approved: String, now: String },
    /// The task is for one Computer, and what would start it is on another.
    Elsewhere { approved: String, here: String },
    /// What the task would run as is not what it was said yes to: the words say which part changed.
    Changed(&'static str),
    /// No grant covers the task (the owner of the grants says what is missing).
    Grant(String),
    /// The budget of the folder is spent.
    Budget(String),
    /// A task that changes files needs a Worktree of its own, and none can be made: it is not started in the working folder instead.
    Isolation(String),
    /// The start did nothing, for certain: the task waits and may be tried again.
    NotStarted(String),
    /// A start may have been made, and it cannot be told: nothing is sent again until a person says what became of it.
    Unproven(String),
    /// The brief of the task is no longer kept.
    NoBrief,
    /// The Thread of the task is not there any more, so there is nothing to send to: a new task is asked for.
    #[cfg(any(test, not(feature = "gui")))]
    NoThread,
    /// The Computer could not be asked whether the Thread of the task is there.
    #[cfg(any(test, not(feature = "gui")))]
    Unasked,
    /// A message was refused at the door, for certain: nothing was sent.
    #[cfg(any(test, not(feature = "gui")))]
    NotSent(String),
    /// A message may have been sent, and it cannot be told: it is not sent again for the same press until a person says what became of it.
    #[cfg(any(test, not(feature = "gui")))]
    SendUnproven(String),
    /// A stop was refused at the door, for certain: the Thread is as it was.
    NotStopped(String),
    /// A stop may have been made, and it cannot be told.
    StopUnproven(String),
    /// The Thread that asked is no task's Thread.
    NotATasksThread,
    /// An answer was refused at the door, for certain: the question is open as it was.
    #[cfg(any(test, not(feature = "gui")))]
    NotAnswered(String),
    /// An answer may have reached the Thread, and it cannot be told.
    #[cfg(any(test, not(feature = "gui")))]
    AnswerUnproven(String),
}

impl From<Fault> for Refused {
    fn from(fault: Fault) -> Refused {
        Refused::Fault(fault)
    }
}

/// An account as a person reads it: its name, or that there is none.
fn account_words(account: &str) -> &str {
    if account.is_empty() { "no account" } else { account }
}

/// A Computer as a person reads it: its name, or that it is this one.
fn computer_words(host: &str) -> &str {
    if host.is_empty() { "this Computer" } else { host }
}

impl fmt::Display for Refused {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Assistant(barred) => fmt::Display::fmt(barred, out),
            Refused::ForeignThread => out.write_str("this Thread is the conversation of another assistant: a task is handed out from the conversation of the assistant that is answerable for it"),
            Refused::Fault(fault) => fmt::Display::fmt(fault, out),
            Refused::Account { approved, now } => write!(
                out,
                "the agent is signed in as {} and the task was said yes to as {}: take the task back and ask for it again",
                account_words(now),
                account_words(approved)
            ),
            Refused::Elsewhere { approved, here } => {
                write!(out, "the task is for {} and this would start it on {}: take the task back and ask for it again", computer_words(approved), computer_words(here))
            }
            Refused::Changed(what) => write!(out, "{what} changed since the task was said yes to: take it back and ask for it again"),
            Refused::Grant(words) | Refused::Budget(words) => out.write_str(words),
            Refused::Isolation(words) => write!(out, "no Worktree of its own can be made for this task, and it is not started in the working folder instead: {words}"),
            Refused::NotStarted(why) => write!(out, "nothing was started: {why}"),
            Refused::Unproven(why) => write!(out, "it cannot be told whether the task was started, so nothing is sent again until you say what became of it: {why}"),
            Refused::NoBrief => out.write_str("the brief of the task is no longer kept: take the task back and ask for it again"),
            #[cfg(any(test, not(feature = "gui")))]
            Refused::NoThread => out.write_str("the Thread of the task is not there any more: ask for a new task"),
            #[cfg(any(test, not(feature = "gui")))]
            Refused::Unasked => out.write_str("the Computer could not be asked whether the Thread of the task is there"),
            #[cfg(any(test, not(feature = "gui")))]
            Refused::NotSent(why) => write!(out, "nothing was sent: {why}"),
            #[cfg(any(test, not(feature = "gui")))]
            Refused::SendUnproven(why) => write!(out, "it cannot be told whether the message arrived, so it is not sent again for this press until you say what became of it: {why}"),
            Refused::NotStopped(why) => write!(out, "the Thread was not stopped: {why}"),
            Refused::StopUnproven(why) => write!(out, "it cannot be told whether the Thread was stopped: {why}"),
            Refused::NotATasksThread => out.write_str("that Thread is not the Thread of any task"),
            #[cfg(any(test, not(feature = "gui")))]
            Refused::NotAnswered(why) => write!(out, "the answer was not given: {why}"),
            #[cfg(any(test, not(feature = "gui")))]
            Refused::AnswerUnproven(why) => write!(out, "it cannot be told whether the answer arrived, so it is not sent again until you say what became of it: {why}"),
        }
    }
}
