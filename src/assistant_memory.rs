//! What an assistant is told to keep in mind, and what it did: two lists that a person reads and corrects, kept apart.
//!
//! DECISIONS are a few words that a person approved for one assistant in one Project ("keep the ZIP"), with where they came from. HISTORY (`history`) is what the assistant did there, made from the
//! records that the tasks and the triggers already keep. A decision is a rule that a person made and can change; a row of the history is something that happened and that nobody changes. The two are
//! never one list and never one file: a file that is lost or broken takes the other with it nowhere.
//!
//! ## What is kept, and what never is
//!
//! One file for the person (`file`), versioned, bounded and written whole or not at all, and every change is made under the one turn that two windows take (`store`). It holds the words that were
//! approved, the id of the assistant and of the Project they are for, the agent's name for the conversation they came from and the number of one message, and which conversation or task they were handed
//! to. It holds no secret, no attachment, no text of a Thread and nothing an agent keeps of its own: no rules file or other file of an agent is ever written, and a person's words are only ever put
//! in front of work that the assistant starts, once.
//!
//! ## What a person can rely on
//!
//! - Nothing is a decision until a person says yes. A proposal (`Book::put_forward`, from the assistant) is shown and is INERT: no work is given it. `Book::save` is a person's yes.
//! - A decision is its assistant's and its Project's alone. Two Projects with one name are two (`ProjectId` is the Computer and the real place), the personal assistant is a different owner from a
//!   Project's assistant in the same Project, and a Project that is taken back leaves the decisions out of reach (`scope::Standing`) and still removable.
//! - Words are given to new work only for the agent, the Computer, the account and the conversation that the assistant was set up for (`context`), bounded, and never twice to one conversation. A
//!   decision is never a permission: nothing here reads or makes a grant.
//! - A change is made from a view of one decision and refused when it has changed since (`Fault::Stale`). The words can be corrected and the correction taken back; a decision can be made narrower,
//!   never wider. Removing a decision takes it and its marks away; what an agent was already told stays in the agent's own history, and the person is told how many conversations that is.
//! - Where a decision came from is the agent's own name for the conversation and a message number (`source`): the window opens that and only that, and only where the assistant has the conversation.
//!   Where it cannot be told, nothing is opened in its place.
//!
//! ## The shape of it
//!
//! - `id`, `record`, `words`: the id of a decision, what is kept of one and of where it was handed, how words and places are made fit to be kept.
//! - `file`, `book`, `store`: where it lies, one read of it in memory with the rules of every change, and the handle that reads it and changes it under the turn.
//! - `scope`: which assistant and which Project a decision may be about, asked of the assistants as they are now.
//! - `context`: the bounded words for new work, and the mark that they were given.
//! - `source`: whether the window may take a person back to where a decision came from.
//! - `keeper`: what a hand-off tells the next agent of the decisions of a Project's own assistant (`handoff::recall`), from the same file and no other.
//! - `history`: the rows of what the assistant did, and what each cost (`NoRequest`, `Unknown` and `Reported` are never one).

pub mod book;
pub(crate) mod capture;
pub mod context;
pub mod file;
pub(crate) mod global_index;
pub mod history;
pub mod id;
pub(crate) mod journal;
pub(crate) mod tidy;
pub mod keeper;
pub(crate) mod readd_guard;
pub mod record;
pub mod scope;
pub mod source;
pub mod store;
pub(crate) mod topic_files;
pub mod words;
pub(crate) mod transfer;

#[cfg(test)]
mod book_tests;
#[cfg(test)]
mod context_tests;
#[cfg(test)]
mod context_rules_tests;
#[cfg(test)]
mod file_tests;
#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
mod topic_roundtrip;
#[cfg(test)]
mod history_way_tests;
#[cfg(test)]
mod keeper_tests;
#[cfg(test)]
mod project_scope_tests;
#[cfg(test)]
mod recipient_tests;
#[cfg(test)]
mod source_tests;

use id::DecisionId;

/// The most decisions in the file, the ones waiting for a yes too.
pub const MOST_DECISIONS: usize = 400;
/// The most decisions of one assistant in one Project.
pub const MOST_PER_PROJECT: usize = 60;
/// The most proposals that wait for a yes for one assistant in one Project: a newer one lets go of the oldest.
pub const MOST_PROPOSED: usize = 12;
/// How many earlier states of a decision are kept to take a change back.
pub const MOST_EARLIER: usize = 5;
/// The most marks of what was handed to which conversation: the oldest go.
pub const MOST_MARKS: usize = 1500;
/// The most rows that could not be read that are kept as they were found.
pub const MOST_UNREAD: usize = 32;
/// The most decisions, and the most letters of them, that are put in front of one piece of work.
pub const MOST_CONTEXT_ITEMS: usize = 24;
pub const MOST_CONTEXT_LETTERS: usize = 3000;

/// Why a change was not made, or what could not be read. It says plainly what to do where there is something to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The disk said no: the words of `io_words::why`.
    Disk(String),
    /// What would be written is longer than this build reads back.
    TooBig,
    /// A newer build wrote the file (this is its version): it is left as it is, and nothing is written over it until that build is back.
    Newer(u64),
    /// The file could not be read and could not be kept beside itself either (the words say why): nothing is written over it.
    Unreadable(String),
    /// Words that cannot be kept; the sentence says which and why.
    Text(String),
    /// There are as many of these as are kept.
    Full { what: &'static str, most: usize },
    /// The system's generator of random numbers gave only ids that are taken: nothing can be made on it.
    NoId,
    /// No decision has this id: it was removed, or the id is of another file.
    Unknown(DecisionId),
    /// The decision was changed after the caller read it: this is its revision now.
    Stale { revision: u64 },
    /// The assistant or the Project is not one that the decision may be about (the words say which).
    Scope(&'static str),
    /// A decision is made narrower and never wider.
    Wider,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Disk(why) => write!(out, "the decisions could not be saved: {why}"),
            Fault::TooBig => out.write_str("the decisions hold more than Cursio keeps: remove some first"),
            Fault::Newer(version) => write!(out, "the decisions were saved by a newer Cursio (file version {version}); they are left as they are until that Cursio is back"),
            Fault::Unreadable(why) => write!(out, "the file of the decisions could not be read: {why}"),
            Fault::Text(words) => out.write_str(words),
            Fault::Full { what, most } => write!(out, "there are as many {what} as Cursio keeps ({most}): remove some first"),
            Fault::NoId => out.write_str("a new decision could not be told from the others on this computer"),
            Fault::Unknown(_) => out.write_str("there is no such decision: it may have been removed"),
            Fault::Stale { .. } => out.write_str("the decision was changed since it was opened: open it again and make the change once more"),
            Fault::Scope(words) => out.write_str(words),
            Fault::Wider => out.write_str("a decision can be made narrower and never wider: write it again for more"),
        }
    }
}

impl From<crate::assistants::Fault> for Fault {
    fn from(fault: crate::assistants::Fault) -> Fault {
        Fault::Text(fault.to_string())
    }
}

#[cfg(test)]
mod maintenance_tests;
