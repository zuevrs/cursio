//! What the tests of the tasks make again and again: a scratch place, the assistants of a person with one that may work in a project, stand-in facts of the agent that does its work, and a
//! store of tasks on a file. No agent is started, no account is read and no network is asked.

use super::book::Book;
use super::file::{Doc, Found, Loaded};
use super::id::OperationId;
use super::life::{Draft, Proposed};
use super::limits::Limits;
use super::propose::Proposal;
use super::record::{Access, Caller, Executor, Link, Origin};
use super::refusal::Refused;
use super::store::Tasks;
use crate::agents_health::{self, Health};
use crate::assistants::agent::Facts;
use crate::assistants::boundary;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::{Draft as AssistantDraft, Scope, Seat};
use crate::assistants::snapshot::Snapshot;
use crate::assistants::store::Store as People;
use std::path::{Path, PathBuf};

/// The account that the stand-in agent is signed in as.
pub(super) const ACCOUNT: &str = "work";

/// A person with one assistant, `Reviewer`, that talks with claude, works with codex and may be used in the project at `root`.
pub(super) struct World {
    pub people: People,
    pub tasks: Tasks,
    /// The file the tasks are in: a second handle on it (`Tasks::at`) is what a restart is.
    pub tasks_file: PathBuf,
    pub owner: AssistantId,
    pub root: PathBuf,
    codex: Health,
}

impl World {
    /// What is in hand about the agent that does the work: installed and signed in.
    pub fn facts(&self) -> Facts<'_> {
        Facts { health: Some(&self.codex), ..Facts::default() }
    }

    /// The assistants as the file holds them now.
    pub fn read_people(&self) -> Snapshot {
        self.people.read()
    }
}

fn health(key: &str) -> Health {
    let found = agents_health::Found { here: true, signed_in: Some(true), ..agents_health::Found::default() };
    agents_health::judge(crate::vendors::by_key(key).unwrap().spec(), &found, false)
}

/// A new world in a scratch place of its own: the project is `project`, with `src` in it, and the clocks stand at 1000.
pub(super) fn world(tag: &str) -> World {
    let top = crate::testkit::scratch::fresh(&format!("assistant-tasks-{tag}"));
    let root = top.join("project");
    std::fs::create_dir_all(root.join("src")).unwrap();
    let people = People::at(crate::assistants::file::place_in(&top.join("people"))).with_clock(|| 1_000);
    let allowed = boundary::grant("", &root, 1).unwrap();
    let draft = AssistantDraft {
        name: "Reviewer".into(),
        role: "reviews diffs".into(),
        scope: Scope::Personal,
        host: String::new(),
        talks: Seat { agent: "claude".into(), model: None },
        works: Some(Seat { agent: "codex".into(), model: Some("gpt-test".into()) }),
        allowed: vec![allowed],
    };
    let owner = people.create(draft).unwrap();
    let tasks_file = super::file::place_in(&top.join("tasks"));
    let tasks = Tasks::at(tasks_file.clone()).with_clock(|| 1_000);
    World { people, tasks, tasks_file, owner, root, codex: health("codex") }
}

/// What a test asks for, with every part of it said so that a test changes only the one it is about.
#[derive(Clone, Debug)]
pub(super) struct Case {
    pub caller: Caller,
    pub origin: Origin,
    pub press: String,
    pub folder: PathBuf,
    pub access: Access,
    pub title: String,
    pub packet: String,
}

impl Case {
    pub fn proposal<'a>(&'a self, world: &'a World) -> Proposal<'a> {
        Proposal {
            owner: &world.owner,
            caller: &self.caller,
            origin: &self.origin,
            press: matches!(self.origin, Origin::OnDemand).then_some(self.press.as_str()),
            host: "",
            account: ACCOUNT,
            folder: &self.folder,
            access: self.access,
            title: &self.title,
            packet: &self.packet,
        }
    }
}

/// The Thread of the assistant's own conversation, by the name that the agent gave it.
pub(super) fn parent(thread: &str) -> Caller {
    Caller { host: String::new(), agent: "claude".into(), thread: thread.into(), binding: None }
}

/// Where the Thread `native` of a task is, as an event of that Thread says it: an agent called codex, on this Computer.
pub(super) fn child(native: &str) -> Link {
    Link { host: String::new(), agent: "codex".into(), thread: native.into() }
}

/// A read-only task for the whole project, asked for by the press `press` from the Thread `parent-1`.
pub(super) fn case(world: &World, press: &str) -> Case {
    Case {
        caller: parent("parent-1"),
        origin: Origin::OnDemand,
        press: press.into(),
        folder: world.root.clone(),
        access: Access::Read,
        title: "Check the parser".into(),
        packet: "Read src/parser and say whether the error handling is complete.".into(),
    }
}

/// `case`, for a task that changes files.
pub(super) fn edits(world: &World, press: &str) -> Case {
    Case { access: Access::Edit, ..case(world, press) }
}

/// `case`, asked as the world stands, with the standard caps.
pub(super) fn propose(world: &World, case: &Case) -> Result<Proposed, Refused> {
    propose_with(world, case, &Limits::default())
}

pub(super) fn propose_with(world: &World, case: &Case, limits: &Limits) -> Result<Proposed, Refused> {
    world.tasks.propose(&world.read_people(), &world.facts(), limits, &case.proposal(world))
}

/// A folder inside the project of the world, made.
pub(super) fn inside(world: &World, name: &str) -> PathBuf {
    let at = world.root.join(name);
    std::fs::create_dir_all(&at).unwrap();
    at
}

/// The assistant that the pure tests of a `Book` make their tasks for: no assistants are kept, so the id is a fixed one.
pub(super) fn someone() -> AssistantId {
    AssistantId::parse(&format!("asst-{:032x}", 1)).unwrap()
}

/// A task for `Book::propose`, with nothing of the assistants in it: read only, for the project at `/project`, handed out from the Thread `parent-1` and known by `press`.
pub(super) fn draft(press: &str) -> Draft {
    Draft {
        press: press.into(),
        origin: Origin::OnDemand,
        owner: someone(),
        caller: parent("parent-1"),
        executor: Executor { agent: "codex".into(), model: None },
        host: String::new(),
        account: ACCOUNT.into(),
        project: ProjectId::of("", Path::new("/project")),
        folder: "/project".into(),
        access: Access::Read,
        title: "Check the parser".into(),
        packet: "Read src/parser and say whether the error handling is complete.".into(),
    }
}

/// A book that was never written.
pub(super) fn empty_book() -> Book {
    Book::from_loaded(Loaded { doc: Doc::empty(), found: Found::Nothing })
}

/// The task `press` made in `book`, said yes to and with a try to start marked by the run `run`: where a test of what comes after a claim begins.
pub(super) fn claimed(book: &mut Book, press: &str, run: &str) -> OperationId {
    let id = book.propose(draft(press), &Limits::default(), 10).unwrap().id;
    book.approve(&id, "grant-1", 11).unwrap();
    book.claim(&id, run, &Limits::default(), 12).unwrap();
    id
}
