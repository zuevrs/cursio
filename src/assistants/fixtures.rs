//! What the tests of the assistants make again and again (the tests of the window use them too): a file in a folder of its own, a store on it, drafts of the two scopes and a read of a file that was never written.

use super::file::{self, Doc, Found, Loaded};
use super::id::ProjectId;
use super::record::{Allowed, Draft, Scope, Seat};
use super::snapshot::Snapshot;
use super::store::Store;
use std::path::{Path, PathBuf};

/// Where the file of a test lies: under a folder that is the test's own, with nothing in it.
pub(crate) fn place(tag: &str) -> PathBuf {
    file::place_in(&crate::testkit::scratch::fresh(&format!("assistants-{tag}")))
}

/// A store on the file at `path`, with a clock that stands at 1000.
pub(crate) fn store_at(path: &Path) -> Store {
    Store::at(path.to_path_buf()).with_clock(|| 1_000)
}

/// An agent by the key of its card, with no model said.
pub(crate) fn seat(agent: &str) -> Seat {
    Seat { agent: agent.to_string(), model: None }
}

/// The Project at `root` on this Computer, as it is when it has been allowed to an assistant.
pub(crate) fn allowed(root: &str) -> Allowed {
    Allowed { project: ProjectId::of("", Path::new(root)), root: root.to_string(), folder: None, since: 0 }
}

/// The draft of a personal assistant that talks with one agent and works with none.
pub(crate) fn personal(name: &str) -> Draft {
    Draft { name: name.into(), role: "reviews diffs".into(), scope: Scope::Personal, host: String::new(), talks: seat("claude"), works: None, allowed: Vec::new() }
}

/// The draft of the assistant of the Project at `root`.
pub(crate) fn of_project(name: &str, root: &str) -> Draft {
    let one = allowed(root);
    Draft { scope: Scope::Project { project: one.project.clone() }, allowed: vec![one], ..personal(name) }
}

/// What a read of a file that was never written gives.
pub(crate) fn empty() -> Snapshot {
    Snapshot::from_loaded(Loaded { doc: Doc::empty(), found: Found::Nothing })
}

/// What the computer would say of the agent `key` for what was found of it: a stand-in for the files that the real facts are made from, so that no agent is started and no account is read.
pub(crate) fn health(key: &str, found: crate::agents_health::Found) -> crate::agents_health::Health {
    crate::agents_health::judge(crate::vendors::by_key(key).unwrap().spec(), &found, false)
}

/// What is found of an agent that is installed and signed in.
pub(crate) fn signed_in() -> crate::agents_health::Found {
    crate::agents_health::Found { here: true, signed_in: Some(true), ..crate::agents_health::Found::default() }
}
