//! What the tests of the triggers make again and again: a world with one assistant that may work in a project, stand-ins for the agents, the grants, the budget and the disk, and a PROCESS that wires them
//! to a driver the way a program that uses it would. No agent is started, no account is read, no network is asked and no model is called: a "Thread" here is a line in a list.
//!
//! `Rig::run` is one run of the program: a second call is a restart, on the files as the first left them and with nothing remembered in memory.

use super::book::Book;
use super::claim::{Advance, Want};
use super::door::TaskDoor;
use super::driver::{Driver, Meter, Remembered, Woke};
use super::file::{Doc, Found, Loaded};
use super::limits::{Active, Caps};
use super::make::{Draft, Make};
use super::record::{Cause, Quota, Receipt, Spent, State, TriggerId};
use super::store::Triggers;
use super::watch::{Cache, Eyes, Seen, Trouble};
use crate::agents_health::{self, Health};
use crate::assistant_tasks::dispatch::{Dispatcher, Here};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::limits::Limits;
use crate::assistant_tasks::phase::{Outcome, Phase};
use crate::assistant_tasks::ports::{Authority, Failed, Finder, Found as ThreadFound, Lookup, Spend, StartRequest, Started, Starter, Verdict};
use crate::assistant_tasks::propose::Proposal;
use crate::assistant_tasks::record::{Access, AskState, Asked, Caller, Kind, Link, Operation, Origin, Report};
use crate::assistant_tasks::store::Tasks;
use crate::assistants::agent::Facts;
use crate::assistants::boundary;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::{Draft as AssistantDraft, Scope, Seat};
use crate::assistants::store::Store as People;
use crate::config::Config;
use crate::zone::Zone;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A moment to start from: in January 2027.
pub(super) const T0: i64 = 1_800_000_000;
/// The account that the stand-in agent is signed in as.
pub(super) const ACCOUNT: &str = "work";

fn health(key: &str) -> Health {
    let found = agents_health::Found { here: true, signed_in: Some(true), ..agents_health::Found::default() };
    agents_health::judge(crate::vendors::by_key(key).unwrap().spec(), &found, false)
}

/// The Thread of the assistant's own conversation, by the name that the agent gave it.
pub(super) fn parent(thread: &str) -> Caller {
    Caller { host: String::new(), agent: "claude".into(), thread: thread.into(), binding: None }
}

/// An assistant that the pure tests of a book make their triggers for.
pub(super) fn someone() -> AssistantId {
    AssistantId::parse(&format!("asst-{:032x}", 1)).unwrap()
}

/// A book that was never written.
pub(super) fn bare() -> Book {
    Book::from_loaded(Loaded { doc: Doc::empty(), found: Found::Nothing })
}

/// A trigger in `book` that is ON from `T0`, without a trial: for the tests of what is decided once it is on. Where it works is a folder that is not looked at.
pub(super) fn bare_trigger(book: &mut Book, assistant: &AssistantId, when: &str, quota: Quota) -> TriggerId {
    let draft = Draft {
        assistant: assistant.clone(),
        project: ProjectId::of("", Path::new("/project")),
        folder: "/project".into(),
        name: "Watch the build".into(),
        when: when.into(),
        tz: None,
        brief: "Look at what changed and say whether it needs a person.".into(),
        access: Access::Read,
        source: parent("parent-1"),
        quota,
    };
    let id = book.create(draft, T0, &Zone::named("+03:00").unwrap()).unwrap();
    let at = book.slot(&id).unwrap();
    let one = book.trigger_mut(at);
    one.state = State::Enabled { since: T0 };
    one.cursor.handled = Some(T0);
    id
}

/// What a wake at the moment `due` of a time asks.
pub(super) fn time_want(book: &Book, id: &TriggerId, due: i64) -> Want {
    Want {
        trigger: id.clone(),
        cause: Cause::Time { due },
        key: super::event::time_key(due),
        advance: Advance::Time { due, once: false },
        memory: 0,
        defer: false,
        active: Active::default(),
        passed: 0,
        seen: book.get(id).unwrap().revision,
        note: String::new(),
    }
}

/// Makes the receipt `n` of the trigger a run that is over: a Thread was started for it and it ended well.
pub(super) fn finish(book: &mut Book, id: &TriggerId, n: u64) {
    let slot = book.receipt_slot(id, n).unwrap();
    let line = book.receipt_mut(slot);
    line.stage = super::record::Stage::Finished;
    line.native = Some(format!("thread-{n}"));
}

/// A person with one assistant, `Reviewer`, that talks with claude, works with codex and may be used in the project at `root`; and the files that triggers and tasks are kept in.
pub(super) struct World {
    pub top: PathBuf,
    pub root: PathBuf,
    pub people: People,
    pub tasks: Tasks,
    pub tasks_file: PathBuf,
    pub triggers: Triggers,
    pub triggers_file: PathBuf,
    pub owner: AssistantId,
    codex: Health,
}

impl World {
    /// What is in hand about the agent that does the work: installed and signed in.
    pub fn facts(&self) -> Facts<'_> {
        Facts { health: Some(&self.codex), ..Facts::default() }
    }
}

pub(super) fn world(tag: &str) -> World {
    let top = crate::testkit::scratch::fresh(&format!("assistant-triggers-{tag}"));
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
    let tasks_file = crate::assistant_tasks::file::place_in(&top.join("tasks"));
    let tasks = Tasks::at(tasks_file.clone()).with_clock(|| 1_000);
    let triggers_file = super::file::place_in(&top.join("triggers"));
    let triggers = Triggers::at(triggers_file.clone());
    World { top, root, people, tasks, tasks_file, triggers, triggers_file, owner, codex: health("codex") }
}

/// What the stand-in agents answer to the next start.
#[derive(Clone, Copy, Debug)]
pub(super) enum Reply {
    Thread,
    /// A refusal at the door: nothing is made, for certain.
    Nothing(&'static str),
    /// The request never arrived and no answer came.
    LostBefore(&'static str),
    /// The request arrived, the Thread was made, and no answer came.
    LostAfter(&'static str),
}

#[derive(Default)]
struct AgentState {
    script: VecDeque<Reply>,
    /// The key a start was made with, and the Thread's own name.
    sessions: Vec<(String, String)>,
    asked: usize,
}

/// Agents that are stand-ins: they start Threads (`Starter`) and are looked up (`Finder`) from one list.
#[derive(Default)]
pub(super) struct Agents(Mutex<AgentState>);

impl Agents {
    pub fn script(&self, replies: impl IntoIterator<Item = Reply>) {
        self.0.lock().unwrap().script.extend(replies);
    }

    /// How many times an agent was asked to start a Thread, a repeat of the same start included: the number of times a model could have been woken.
    pub fn asked(&self) -> usize {
        self.0.lock().unwrap().asked
    }
}

impl Starter for Agents {
    fn computer(&self) -> &str {
        ""
    }

    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
        let mut state = self.0.lock().unwrap();
        state.asked += 1;
        if let Some(have) = state.sessions.iter().find(|session| session.0 == request.key) {
            return Ok(Started { native: have.1.clone() });
        }
        let make = |state: &mut AgentState| {
            let native = format!("thread-{}", state.sessions.len() + 1);
            state.sessions.push((request.key.to_string(), native.clone()));
            native
        };
        match state.script.pop_front().unwrap_or(Reply::Thread) {
            Reply::Thread => Ok(Started { native: make(&mut state) }),
            Reply::Nothing(why) => Err(Failed::Nothing(why.to_string())),
            Reply::LostBefore(why) => Err(Failed::Unknown(why.to_string())),
            Reply::LostAfter(why) => {
                make(&mut state);
                Err(Failed::Unknown(why.to_string()))
            }
        }
    }
}

impl Finder for Agents {
    fn find(&self, lookup: &Lookup<'_>) -> ThreadFound {
        let state = self.0.lock().unwrap();
        let hit = state.sessions.iter().find(|session| lookup.key.is_some_and(|key| session.0 == key) || lookup.native.is_some_and(|native| session.1 == native));
        match hit {
            Some((_, native)) => ThreadFound::Live { native: native.clone() },
            None => ThreadFound::Gone,
        }
    }
}

/// The owner of the grants: it covers every task with one grant, or none.
pub(super) struct Grants {
    answer: Mutex<Result<String, String>>,
    checks: AtomicUsize,
}

impl Grants {
    pub fn covering() -> Grants {
        Grants { answer: Mutex::new(Ok("grant-1".to_string())), checks: AtomicUsize::new(0) }
    }

    pub fn none() -> Grants {
        Grants { answer: Mutex::new(Err("no grant lets this assistant hand work to another agent yet".to_string())), checks: AtomicUsize::new(0) }
    }

    pub fn allow(&self) {
        *self.answer.lock().unwrap() = Ok("grant-1".to_string());
    }

    /// From now on no grant covers a task.
    pub fn refuse(&self, words: &str) {
        *self.answer.lock().unwrap() = Err(words.to_string());
    }

    pub fn checks(&self) -> usize {
        self.checks.load(Ordering::SeqCst)
    }
}

impl Authority for Grants {
    fn check(&self, _task: &Operation) -> Verdict {
        self.checks.fetch_add(1, Ordering::SeqCst);
        match &*self.answer.lock().unwrap() {
            Ok(grant) => Verdict::Covered { grant: grant.clone() },
            Err(words) => Verdict::Refused(words.clone()),
        }
    }
}

/// A budget that is spent, or not.
#[derive(Default)]
pub(super) struct Budget(Mutex<Option<String>>);

impl Budget {
    pub fn spend_all(&self, words: &str) {
        *self.0.lock().unwrap() = Some(words.to_string());
    }
}

impl Spend for Budget {
    fn over(&self, _folder: &Path) -> Option<String> {
        self.0.lock().unwrap().clone()
    }
}

/// What the agents said their runs cost: nothing, until a test says it.
#[derive(Default)]
pub(super) struct Costs(Mutex<Option<Spent>>);

impl Costs {
    pub fn say(&self, spent: Option<Spent>) {
        *self.0.lock().unwrap() = spent;
    }
}

impl Meter for Costs {
    fn spent(&self, _task: &Operation) -> Option<Spent> {
        *self.0.lock().unwrap()
    }
}

/// The disk's files as a test says they are: what the next look finds, and how many looks were made.
pub(super) struct Sight {
    next: Mutex<Result<String, Trouble>>,
    looks: AtomicUsize,
    asked: Mutex<Vec<(PathBuf, String)>>,
}

impl Sight {
    pub fn new() -> Sight {
        Sight { next: Mutex::new(Ok("files-0".to_string())), looks: AtomicUsize::new(0), asked: Mutex::new(Vec::new()) }
    }

    /// Where, and for which glob, the looks were made.
    pub fn asked(&self) -> Vec<(PathBuf, String)> {
        self.asked.lock().unwrap().clone()
    }

    pub fn files(&self, fingerprint: &str) {
        *self.next.lock().unwrap() = Ok(fingerprint.to_string());
    }

    pub fn fail(&self, trouble: Trouble) {
        *self.next.lock().unwrap() = Err(trouble);
    }

    pub fn looks(&self) -> usize {
        self.looks.load(Ordering::SeqCst)
    }
}

impl Eyes for Sight {
    fn look(&self, folder: &Path, glob: &str, _cache: &mut Cache) -> Result<Seen, Trouble> {
        self.looks.fetch_add(1, Ordering::SeqCst);
        self.asked.lock().unwrap().push((folder.to_path_buf(), glob.to_string()));
        self.next.lock().unwrap().clone().map(|fingerprint| Seen { fingerprint, files: 1 })
    }
}

/// One run of the program: a driver on the files, the doors of a task, and what a person's own press goes through.
pub(super) struct Process<'a> {
    pub driver: Driver<'a>,
    pub dispatcher: &'a Dispatcher<'a>,
    pub here: Here<'a>,
}

/// How a task of the task layer ends, for the tests that need it to: the task layer is the one that knows, and these are the words it would write.
pub(super) enum How {
    Done(&'static str),
    Blocked(&'static str),
    Failed(&'static str),
    Stopped,
}

pub(super) struct Rig {
    pub world: World,
    pub agents: Agents,
    pub grants: Grants,
    pub budget: Budget,
    pub costs: Costs,
    pub sight: Sight,
    pub config: Config,
    pub account: String,
}

impl Rig {
    pub fn new(tag: &str) -> Rig {
        Rig::with_grants(tag, Grants::covering())
    }

    pub fn with_grants(tag: &str, grants: Grants) -> Rig {
        Rig { world: world(tag), agents: Agents::default(), grants, budget: Budget::default(), costs: Costs::default(), sight: Sight::new(), config: Config::default(), account: ACCOUNT.to_string() }
    }

    /// One run of the program. A second call is a restart.
    pub fn run<T>(&self, then: impl FnOnce(&Process<'_>) -> T) -> T {
        let dispatcher = Dispatcher::new(&self.world.tasks, &self.world.people, &self.agents, &self.agents, "run-test").granting(&self.grants).metered(&self.budget);
        let here = Here { facts: self.world.facts(), account: &self.account, config: &self.config };
        let door = TaskDoor { dispatcher: &dispatcher, here };
        let driver = Driver::new(&self.world.triggers, &self.world.tasks, &door, &self.sight, &self.costs, Caps::default());
        then(&Process { driver, dispatcher: &dispatcher, here })
    }

    /// One run of the program that is handed what an earlier one remembered (`Remembered::default()` where none did), and hands on what it remembers: a program that makes a driver for each step.
    pub fn run_remembering<T>(&self, past: Remembered, then: impl FnOnce(&Driver<'_>) -> T) -> (T, Remembered) {
        let dispatcher = Dispatcher::new(&self.world.tasks, &self.world.people, &self.agents, &self.agents, "run-test").granting(&self.grants).metered(&self.budget);
        let here = Here { facts: self.world.facts(), account: &self.account, config: &self.config };
        let door = TaskDoor { dispatcher: &dispatcher, here };
        let driver = Driver::new(&self.world.triggers, &self.world.tasks, &door, &self.sight, &self.costs, Caps::default()).remembering(past);
        let out = then(&driver);
        (out, driver.into_remembered())
    }

    /// A trigger of the assistant, in the project, made switched off, that only looks.
    pub fn trigger(&self, when: &str) -> TriggerId {
        self.trigger_with(when, Access::Read, Quota::default())
    }

    pub fn trigger_with(&self, when: &str, access: Access, quota: Quota) -> TriggerId {
        let tz = if when.starts_with("on ") { None } else { Some("+03:00".to_string()) };
        let ask = Make {
            assistant: self.world.owner.clone(),
            folder: self.world.root.clone(),
            name: "Watch the build".into(),
            when: when.into(),
            tz,
            brief: "Look at what changed and say whether it needs a person.".into(),
            access,
            source: parent("parent-1"),
            quota,
        };
        self.world.triggers.make(&self.world.people, &self.world.tasks, ask, T0).unwrap()
    }

    pub fn book(&self) -> Book {
        self.world.triggers.read()
    }

    pub fn receipt(&self, id: &TriggerId, n: u64) -> Receipt {
        self.book().receipt(id, n).cloned().unwrap()
    }

    /// The newest receipt of the trigger.
    pub fn last(&self, id: &TriggerId) -> Receipt {
        self.book().latest_of(id).cloned().unwrap()
    }

    /// The task that the run `n` of the trigger made.
    pub fn task_of(&self, id: &TriggerId, n: u64) -> OperationId {
        self.receipt(id, n).task.unwrap()
    }

    pub fn task(&self, task: &OperationId) -> Operation {
        self.world.tasks.read().get(task).cloned().unwrap()
    }

    /// What the task layer holds of a task, written as the task layer would write it.
    pub fn edit_task(&self, task: &OperationId, edit: impl FnOnce(&mut Operation)) {
        let mut loaded = crate::assistant_tasks::file::load(&self.world.tasks_file);
        let mut edit = Some(edit);
        for row in &mut loaded.doc.operations {
            let mut op: Operation = serde_json::from_value(row.clone()).unwrap();
            if op.id == *task
                && let Some(edit) = edit.take()
            {
                edit(&mut op);
                *row = serde_json::to_value(&op).unwrap();
            }
        }
        assert!(edit.is_none(), "the task is in the file");
        loaded.doc.revision += 1;
        crate::assistant_tasks::file::save(&self.world.tasks_file, &loaded.doc).unwrap();
    }

    /// A task that the assistant's own Thread handed out by itself (a helper), started: it takes a place whoever asked for it.
    pub fn helper(&self, process: &Process<'_>, press: &str) -> OperationId {
        let people = self.world.people.read();
        let caller = parent("parent-1");
        let origin = Origin::OnDemand;
        let ask = Proposal {
            owner: &self.world.owner,
            caller: &caller,
            origin: &origin,
            press: Some(press),
            host: "",
            account: ACCOUNT,
            folder: &self.world.root,
            access: Access::Read,
            title: "Help",
            packet: "Read src and say what is there.",
        };
        let id = self.world.tasks.propose(&people, &self.world.facts(), &Limits::default(), &ask).unwrap().id;
        process.dispatcher.approve(&id, &process.here).unwrap();
        process.dispatcher.dispatch(&id, &process.here).unwrap();
        id
    }

    /// The task ended as `how` says.
    pub fn end(&self, task: &OperationId, how: How) {
        self.edit_task(task, |op| {
            let native = op.child.as_ref().map(|child| child.native.clone()).unwrap_or_default();
            let link = Link { host: String::new(), agent: "codex".into(), thread: native };
            op.phase = Phase::Ended;
            match how {
                How::Done(text) => {
                    op.outcome = Some(Outcome::Done);
                    op.report = Some(Report { kind: Kind::Result, text: text.into(), at: 1, link, cut: false });
                }
                How::Blocked(text) => {
                    op.outcome = Some(Outcome::Blocked);
                    op.report = Some(Report { kind: Kind::Blocker, text: text.into(), at: 1, link, cut: false });
                }
                How::Failed(note) => {
                    op.outcome = Some(Outcome::Failed);
                    op.note = Some(note.into());
                }
                How::Stopped => op.outcome = Some(Outcome::Stopped),
            }
        });
    }

    /// The Thread of the task asks a question.
    pub fn ask(&self, task: &OperationId, question: &str) {
        self.edit_task(task, |op| {
            op.phase = Phase::NeedsAnswer;
            op.asks.push(Asked { request: "q-1".into(), seq: 0, text: question.into(), at: 1, until: None, state: AskState::Open, kind: Default::default() });
        });
    }

    /// Tries the trigger by hand (a Thread starts), lets the run end well, and switches the trigger on at `now`.
    pub fn arm(&self, process: &Process<'_>, id: &TriggerId, now: i64) {
        let n = self.book().get(id).unwrap().cursor.seq + 1;
        let woke = process.driver.run_now(id, Cause::Trial, now).unwrap();
        assert_eq!(woke, Woke::Started { n }, "the trial starts a Thread");
        self.end(&self.task_of(id, n), How::Done("looked at the project"));
        assert!(process.driver.settle(now) >= 1, "the trial is brought up to date");
        process.driver.enable(id, now).unwrap();
    }
}
