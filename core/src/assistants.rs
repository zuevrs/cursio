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
//! - `naming`: finding an assistant by the name that was typed, and renaming one without giving its name to another by chance.
//! - `boundary`: which Projects and folders an assistant may be used in, looked at on the disk when it is looked up and when it is used.
//! - `agent`: whether the agent that was set up for it can be used now, from facts in hand (installed, signed in, what its session can do, its models); no other agent takes its place.
//! - `binding`: what ties an assistant to a conversation and to tasks, with the Project that owns them and who they are for; a new account is a new binding and carries nothing of the old.
//! - `lifecycle`: changing what an assistant is set up with, putting it away, bringing it back, and letting go of one that was put away.
//! - `permit`: the one question asked at each use: the assistant, the folder, the agent and the account that a use is for, all read again now.
//! - `record`: the data of an assistant.
//! - `snapshot`: one read of the file in memory, with every rule of what may be changed.
//! - `store`: reads the file, and changes it under the turn that two windows take.
//! - `sheet`: what the sheet that makes or changes an assistant holds, how it is saved (all of it or none of it) and what a change ends.
//! - `derive`: filling that sheet for a new assistant from another assistant's role and agents, or from the words of picked messages; nothing else comes over, and nothing is made until the sheet is saved.
//! - `lines`: the lines of the assistants in the sidebar, how each stands, and the steps of the keys among them.
//! - `mentions`: what an `@` in the field of a Thread offers of the assistants, and why a name that was typed cannot be chosen.
//! - `handover`: what goes from a Thread to an assistant, shown before it is sent and checked again at the press.
//! - `opening`: opening an assistant, the one Thread it has in a Project: begun, gone back to, or said to be lost.
//!
//! ## Who asks what
//!
//! Three kinds of caller come here, each with a short list, and none reads the file or writes a field of an assistant itself (the fields are public to be read).
//!
//! - The window (the list, the form, `@` completion): `Store::read` gives a `Snapshot`, and `active`, `all`, `get`, `mention` and `suggest` answer from it; `Assistant::allowed_state` says what each Project's
//!   folder is now and `Assistant::standing` whether the agent can be used. A change is `Store::create`, `edit`, `rename`, `release_former_name`, `allow_folder`, `revoke_project`, `archive`, `restore` or
//!   `let_go`, made from the `revision` that the form was opened at; a `Fault` is shown in its own words.
//! - Memory (whatever an assistant remembers): it is kept under the `AssistantId`, and what belongs to one conversation (a note, a permission that was answered `always`) under its `BindingId`, never under
//!   a name and never under the id alone, so that a new account starts with none of it. `Snapshot::get` says whether the assistant is still there, and `owner_of_conversation` and `owner_of_task` whose a
//!   conversation or a task is.
//! - Dispatch (what hands an assistant work and starts its Thread): `Snapshot::permit` is asked at each use and again before a conversation is gone back to. Once the agent has said its conversation,
//!   `Store::bind` ties it to who it ran as, `attach_conversation` and `attach_task` record the ids, and `close_binding` and `end_account` say when they end.

pub mod agent;
pub mod binding;
pub mod project_files;
pub mod boundary;
pub mod connectors;
pub mod package;
pub mod channels;
pub mod inbox;
pub mod remote;
pub mod delegation;
pub mod derive;
pub mod file;
pub mod handover;
pub mod id;
pub mod request;
pub mod routing;
pub mod holder;
pub mod lifecycle;
pub mod lines;
pub mod mentions;
pub mod names;
pub mod naming;
#[path = "workspace/assistant_persona/save.rs"]
pub mod persona_save;
pub mod opening;
pub mod reopen;
pub mod permit;
pub mod record;
pub mod sheet;
pub mod snapshot;
pub mod soul;
pub mod store;

#[cfg(test)]
mod agent_tests;
#[cfg(test)]
mod allow_tests;
#[cfg(test)]
mod binding_tests;
#[cfg(test)]
mod boundary_tests;
#[cfg(all(test, windows))]
mod boundary_windows_tests;
#[cfg(test)]
mod derive_tests;
#[cfg(test)]
mod file_tests;
#[cfg(any(test, test_support))]
pub mod fixtures;
#[cfg(test)]
mod handover_tests;
#[cfg(test)]
mod holder_tests;
#[cfg(test)]
mod home_names_tests;
#[cfg(test)]
mod home_refused_tests;
#[cfg(test)]
mod journey_tests;
#[cfg(test)]
mod lifecycle_tests;
#[cfg(test)]
mod lines_tests;
#[cfg(test)]
mod mentions_tests;
#[cfg(test)]
mod naming_tests;
#[cfg(test)]
mod opening_tests;
#[cfg(test)]
mod permit_tests;
#[cfg(test)]
mod record_tests;
#[cfg(test)]
mod sheet_tests;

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
    /// No assistant has this id: it was let go of, or the id is of another file.
    Unknown(id::AssistantId),
    /// The assistant is archived: it has to be brought back before it is changed.
    Archived(id::AssistantId),
    /// An assistant of the scope has the name already (this is its id).
    NameTaken { by: id::AssistantId },
    /// An assistant of the scope had the name once and keeps it until it lets go of it (this is its id).
    NameWasUsed { by: id::AssistantId },
    /// The assistant was changed after the caller read it: this is its revision now.
    Stale { revision: u64 },
    /// The folder cannot be named for the assistant.
    Place(boundary::Denied),
    /// The assistant has no binding with this id.
    NoBinding(id::BindingId),
    /// The binding is not for the use that was asked of it.
    Binding(binding::Mismatch),
    /// The folder of its own that a personal assistant works in could not be made (the words of `io_words::why_at` say why): the assistant is kept as it is, allowed nowhere, and the same
    /// call is made again once the folder can be made, for the assistant is the same one.
    Home(String),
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
            Fault::Unknown(_) => out.write_str("there is no such assistant: it may have been let go of"),
            Fault::Archived(_) => out.write_str("the assistant is archived: bring it back first"),
            Fault::NameTaken { .. } => out.write_str("another assistant here has that name: choose another"),
            Fault::NameWasUsed { .. } => out.write_str("another assistant here used to have that name: it has to let go of it first, or choose another"),
            Fault::Stale { .. } => out.write_str("the assistant was changed since it was opened: open it again and make the change once more"),
            Fault::Place(denied) => denied.fmt(out),
            Fault::NoBinding(_) => out.write_str("the assistant has no such binding: it may have been let go of"),
            Fault::Binding(mismatch) => mismatch.fmt(out),
            Fault::Home(why) => write!(out, "a folder of its own could not be made for it: {why}"),
        }
    }
}
