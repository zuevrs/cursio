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
}

impl From<Fault> for Refused {
    fn from(fault: Fault) -> Refused {
        Refused::Fault(fault)
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Assistant(barred) => fmt::Display::fmt(barred, out),
            Refused::ForeignThread => out.write_str("this Thread is the conversation of another assistant: a task is handed out from the conversation of the assistant that is answerable for it"),
            Refused::Fault(fault) => fmt::Display::fmt(fault, out),
        }
    }
}
