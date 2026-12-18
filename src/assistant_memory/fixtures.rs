//! What the tests of the decisions make again and again (the tests of the window use them too): a file in a folder of its own, a handle on it, and the assistants of a person with the Projects they
//! are for.

use super::book::Book;
use super::context::Use;
use super::file::{self, Doc, Found, Loaded};
use super::record::Source;
use super::scope::Anchor;
use super::store::Memory;
use crate::assistants::agent::Part;
use crate::assistants::binding::Identity;
use crate::assistants::fixtures as made;
use crate::assistants::id::{AssistantId, BindingId, ProjectId};
use crate::assistants::record::Draft;
use crate::assistants::snapshot::Snapshot;
use std::path::{Path, PathBuf};

/// Where the file of a test lies: under a folder that is the test's own, with nothing in it.
pub(crate) fn place(tag: &str) -> PathBuf {
    file::place_in(&crate::testkit::scratch::fresh(&format!("assistant-memory-{tag}")))
}

/// A handle on the file at `path`, with a clock that stands at 1000.
pub(crate) fn memory_at(path: &Path) -> Memory {
    Memory::at(path.to_path_buf()).with_clock(|| 1_000)
}

/// What a read of a file that was never written gives.
pub(crate) fn empty() -> Book {
    Book::from_loaded(Loaded { doc: Doc::empty(), found: Found::Nothing })
}

/// The Project at `root` on this Computer.
pub(crate) fn project(root: &str) -> ProjectId {
    ProjectId::of("", Path::new(root))
}

/// Claude on the account whose folder is called `account`, on this Computer.
pub(crate) fn on(account: &str) -> Identity {
    Identity { host: String::new(), agent: "claude".into(), account: account.into() }
}

/// The assistants of a person: Mira, whose Project is `/work/app`; Pavel, whose Project is `/work/other/app` (another folder with the same name); and Ola, a personal assistant that is allowed in both.
pub(crate) struct People {
    pub all: Snapshot,
    pub mira: AssistantId,
    pub pavel: AssistantId,
    pub ola: AssistantId,
    pub app: ProjectId,
    pub other_app: ProjectId,
}

pub(crate) fn people() -> People {
    let mut all = made::empty();
    let mira = all.create(made::of_project("Mira", "/work/app"), 1).unwrap();
    let pavel = all.create(made::of_project("Pavel", "/work/other/app"), 1).unwrap();
    let ola = all.create(Draft { allowed: vec![made::allowed("/work/app"), made::allowed("/work/other/app")], ..made::personal("Ola") }, 1).unwrap();
    People { all, mira, pavel, ola, app: project("/work/app"), other_app: project("/work/other/app") }
}

impl People {
    /// The anchor of `who` in `project`, which has to be one that the assistant is allowed in.
    pub fn anchor(&self, who: &AssistantId, project: &ProjectId) -> Anchor {
        Anchor::check(&self.all, who, project).unwrap()
    }

    /// Mira's talking part tied to a conversation called `conversation` on the account `account`, and the binding.
    pub fn conversation_of_mira(&mut self, conversation: &str, account: &str) -> BindingId {
        let binding = self.all.bind(&self.mira, Part::Talks, &self.app, &on(account), 5).unwrap();
        self.all.attach_conversation(&self.mira, &binding, conversation).unwrap();
        binding
    }
}

/// The work that the decisions of `assistant` in `project` are for: Claude on the account `work`, on this Computer, as what `key` stands for. It borrows the two ids and nothing else of the people.
pub(crate) fn work_of<'a>(assistant: &'a AssistantId, project: &'a ProjectId, key: &'a str) -> Use<'a> {
    Use { assistant, project, host: "", agent: "claude", account: "work", key, binding: None }
}

/// The work that Mira's decisions are for, in her Project.
pub(crate) fn work<'a>(world: &'a People, key: &'a str) -> Use<'a> {
    work_of(&world.mira, &world.app, key)
}

/// Where a decision came from: the conversation `thread` of Claude on this Computer, at the person's third message.
pub(crate) fn source(thread: &str) -> Source {
    Source { host: String::new(), agent: "claude".into(), thread: thread.into(), message: Some(3), task: None, title: "Release notes".into(), at: 7 }
}
