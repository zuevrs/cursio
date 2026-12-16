//! The assistants a person keeps: a name and a role that stand on an agent that is set up already, for the person (Personal) or for one Project, kept between runs.
//!
//! An assistant is a row of data and nothing that runs. It says who it is (an id that nothing about it decides), which agent and model it talks with, which it works
//! with where that is another, which Projects it may be used in, and on which Computer; a later piece of work turns it into a Thread. What is here decides what an
//! assistant IS and what may be done with the record: the window, the memory that an assistant keeps and the queue that hands it work ask this module and decide none of that
//! themselves.
//!
//! ## What is kept, and what never is
//!
//! One file for the person (`file`), versioned, bounded and written whole or not at all. It holds names, roles, the key of an agent card and a model's name, the ids and the
//! folders of the Projects that were allowed, and the ids that tie an assistant to a conversation and to the tasks it was given. It holds no token, no login, no history of a
//! Thread and nothing of an agent's own folder: an agent's own files and the development manager are not read or written here, and nothing is ever made up for a person who
//! has made none (a store that was never written to lists nothing).
//!
//! ## The shape of it
//!
//! - `file`: where it lies, how it is read and written (a newer build's file is left alone, a file that cannot be read is kept beside itself, a write is whole or not at all).
//! - `id`: the ids of an assistant, of a binding and of a Project. Random, and never made of a name, an owner or a scope.
//! - `names`: how a name is cleaned and compared.
//! - `record`: the data of an assistant.
//! - `snapshot`: one read of the file in memory, with every rule of what may be changed.
//! - `store`: reads the file, and changes it under the turn that two windows take.

pub mod file;
pub mod id;
pub mod names;
pub mod record;
pub mod snapshot;
pub mod store;

#[cfg(test)]
mod file_tests;
#[cfg(test)]
mod record_tests;

/// The most assistants in the file, archived ones too: what is more is not made (`Fault::Full`). Archive and let go of one to make room.
pub const MOST_ASSISTANTS: usize = 48;
/// The most Projects that one assistant may be used in.
pub const MOST_ALLOWED: usize = 24;
/// The most rows that could not be read that are kept as they were found.
pub const MOST_UNREAD: usize = 32;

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
    /// The name cannot be kept.
    Name(names::NameFault),
    /// Words that are not a name (a role, an agent's key, a model) cannot be kept; the sentence says which and why.
    Text(String),
    /// There are as many of these as are kept.
    Full { what: &'static str, most: usize },
    /// The scope and the Projects that are allowed do not agree.
    Scope(&'static str),
    /// The system's generator of random numbers gave only ids that are taken: nothing can be made on it.
    NoId,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Disk(why) => write!(out, "the assistants could not be saved: {why}"),
            Fault::TooBig => out.write_str("the assistants hold more than Cursio keeps: archive or remove some"),
            Fault::Newer(version) => write!(out, "the assistants were saved by a newer Cursio (file version {version}); they are left as they are until that Cursio is back"),
            Fault::Unreadable(why) => write!(out, "the file of the assistants could not be read: {why}"),
            Fault::Name(fault) => fault.fmt(out),
            Fault::Text(words) => out.write_str(words),
            Fault::Full { what, most } => write!(out, "there are as many {what} as Cursio keeps ({most}): let go of one first"),
            Fault::Scope(why) => out.write_str(why),
            Fault::NoId => out.write_str("a new assistant could not be told from the others on this computer"),
        }
    }
}
