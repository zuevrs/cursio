//! Stand-ins and a rig for the tests of the grants: a person with one assistant that may work in a project, the doors of a task wired to agents that are only lines in a list, and a switch for
//! whether the agent can be held. No real agent is started, no account is read, no network is asked and no model is called.

use super::book::Approved;
use super::confine::{Confinement, Held};
use super::handoffs::{Handoff, Handoffs, Offer};
use super::ledger::Grants;
use super::packet::{Content, Passage};
use super::refusal::Refused;
use crate::agents_health::{self, Health};
use crate::assistant_tasks::dispatch::{Dispatched, Here};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::limits::Limits;
use crate::assistant_tasks::ports::{AnswerRequest, Failed, Finder, Found, FollowUpRequest, Lookup, StartRequest, Started, Starter, StopRequest, Unmetered};
use crate::assistant_tasks::record::{Access, Caller, Operation, Origin};
use crate::assistant_tasks::store::Tasks;
use crate::assistants::agent::Facts;
use crate::assistants::boundary;
use crate::assistants::id::AssistantId;
use crate::assistants::record::{Draft as AssistantDraft, Scope, Seat};
use crate::assistants::store::Store as People;
use crate::config::Config;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// The account that the stand-in agent is signed in as.
pub(super) const ACCOUNT: &str = "work";

/// One start as the agent was asked for it.
#[derive(Clone, Debug)]
pub(super) struct Seen {
    pub id: OperationId,
    pub key: String,
    pub agent: String,
    pub model: Option<String>,
    pub folder: PathBuf,
    pub access: Access,
    pub first_message: String,
}

/// What the stand-in agent answers to the next start.
#[derive(Clone, Copy, Debug)]
pub(super) enum Reply {
    /// The Thread is made and its id comes back.
    Thread,
    /// The Thread is made and the agent calls it by this name, whatever it is.
    Named(&'static str),
    /// A refusal at the door: nothing is made, for certain.
    Nothing(&'static str),
    /// The request arrived, the Thread was made, and no answer came.
    LostAfter(&'static str),
}

struct Session {
    id: OperationId,
    key: String,
    native: String,
}

#[derive(Default)]
struct State {
    script: VecDeque<Reply>,
    sessions: Vec<Session>,
    seen: Vec<Seen>,
    stops: Vec<String>,
    follow_ups: usize,
    answers: usize,
}

/// Agents that are stand-ins: they start Threads and are looked up from one list, so that what a start made is what a look finds. A start with a key that was used is the same start.
pub(super) struct Agents {
    pause: Duration,
    state: Mutex<State>,
}

impl Agents {
    pub fn new() -> Agents {
        Agents { pause: Duration::ZERO, state: Mutex::default() }
    }

    /// A start that takes this long, so that two presses at one moment overlap.
    pub fn slow(self, pause: Duration) -> Agents {
        Agents { pause, ..self }
    }

    /// What the next starts answer, in order; once these are used every start makes its Thread.
    pub fn script(&self, replies: impl IntoIterator<Item = Reply>) {
        self.state.lock().unwrap().script.extend(replies);
    }

    /// Every start that was asked of the agent, in order.
    pub fn seen(&self) -> Vec<Seen> {
        self.state.lock().unwrap().seen.clone()
    }

    /// How many Threads exist.
    pub fn threads(&self) -> usize {
        self.state.lock().unwrap().sessions.len()
    }

    /// The Threads that were stopped, in order.
    pub fn stops(&self) -> Vec<String> {
        self.state.lock().unwrap().stops.clone()
    }

    /// How many messages and answers reached a Thread.
    pub fn reached(&self) -> (usize, usize) {
        let state = self.state.lock().unwrap();
        (state.follow_ups, state.answers)
    }
}

impl Starter for Agents {
    fn computer(&self) -> &str {
        ""
    }

    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
        if !self.pause.is_zero() {
            std::thread::sleep(self.pause);
        }
        let mut state = self.state.lock().unwrap();
        state.seen.push(Seen {
            id: request.id.clone(),
            key: request.key.to_string(),
            agent: request.agent.to_string(),
            model: request.model.map(str::to_string),
            folder: request.folder.to_path_buf(),
            access: request.access,
            first_message: request.first_message.to_string(),
        });
        if let Some(have) = state.sessions.iter().find(|session| session.key == request.key) {
            return Ok(Started { native: have.native.clone() });
        }
        let make = |state: &mut State, name: Option<&str>| {
            let native = name.map_or_else(|| format!("thread-{}", state.sessions.len() + 1), str::to_string);
            state.sessions.push(Session { id: request.id.clone(), key: request.key.to_string(), native: native.clone() });
            native
        };
        match state.script.pop_front().unwrap_or(Reply::Thread) {
            Reply::Thread => Ok(Started { native: make(&mut state, None) }),
            Reply::Named(name) => Ok(Started { native: make(&mut state, Some(name)) }),
            Reply::Nothing(why) => Err(Failed::Nothing(why.to_string())),
            Reply::LostAfter(why) => {
                make(&mut state, None);
                Err(Failed::Unknown(why.to_string()))
            }
        }
    }

    fn follow_up(&self, _request: &FollowUpRequest<'_>) -> Result<(), Failed> {
        self.state.lock().unwrap().follow_ups += 1;
        Ok(())
    }

    fn answer(&self, _request: &AnswerRequest<'_>) -> Result<(), Failed> {
        self.state.lock().unwrap().answers += 1;
        Ok(())
    }

    fn stop(&self, request: &StopRequest<'_>) -> Result<(), Failed> {
        self.state.lock().unwrap().stops.push(request.native.to_string());
        Ok(())
    }
}

impl Finder for Agents {
    fn find(&self, lookup: &Lookup<'_>) -> Found {
        let state = self.state.lock().unwrap();
        let hit = state
            .sessions
            .iter()
            .find(|session| &session.id == lookup.id && (lookup.key.is_some_and(|key| session.key == key) || lookup.native.is_some_and(|native| session.native == native)));
        match hit {
            Some(session) => Found::Live { native: session.native.clone() },
            None => Found::Gone,
        }
    }
}

/// Whether the agent can be held to what a task was allowed, and in which words: it can, until a test says it cannot.
pub(super) struct Switch {
    state: Mutex<Result<String, String>>,
}

/// How the stand-in agent is held, as the preview says it.
pub(super) const HELD: &str = "it begins in a stand-in mode where the agent asks before it changes anything";

impl Switch {
    pub fn new() -> Switch {
        Switch { state: Mutex::new(Ok(HELD.to_string())) }
    }

    /// From now on the agent cannot be held, and these are the words.
    pub fn cannot(&self, why: &str) {
        *self.state.lock().unwrap() = Err(why.to_string());
    }

    /// From now on the agent can be held, in these words.
    pub fn can(&self, how: &str) {
        *self.state.lock().unwrap() = Ok(how.to_string());
    }
}

impl Confinement for Switch {
    fn hold(&self, _agent: &str, _access: Access) -> Held {
        match &*self.state.lock().unwrap() {
            Ok(how) => Held::Yes { how: how.clone() },
            Err(why) => Held::No { why: why.clone() },
        }
    }
}

fn health(key: &str) -> Health {
    let found = agents_health::Found { here: true, signed_in: Some(true), ..agents_health::Found::default() };
    agents_health::judge(crate::vendors::by_key(key).unwrap().spec(), &found, false)
}

/// A person with one assistant, `Reviewer`, that talks with claude, works with codex and may be used in the project at `root`; the clocks stand at 1000.
pub(super) struct World {
    pub people: People,
    pub tasks: Tasks,
    pub grants: Grants,
    pub owner: AssistantId,
    /// The project's folder, as the system names it (links followed).
    pub root: PathBuf,
    /// The folder that holds the project and the files of the stores.
    pub top: PathBuf,
    codex: Health,
}

impl World {
    /// What is in hand about the agent that does the work: installed and signed in.
    pub fn facts(&self) -> Facts<'_> {
        Facts { health: Some(&self.codex), ..Facts::default() }
    }

    /// Where the file of the yes's lies.
    pub fn grants_file(&self) -> PathBuf {
        super::file::place_in(&self.top.join("grants"))
    }
}

pub(super) fn world(tag: &str) -> World {
    let top = crate::os_fs::canonical(crate::testkit::scratch::fresh(&format!("assistant-grants-{tag}"))).unwrap();
    let root = top.join("project");
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/lib.rs"), "pub fn parse() {}\n").unwrap();
    std::fs::write(root.join("src/other.rs"), "pub fn other() {}\n").unwrap();
    let root = crate::os_fs::canonical(&root).unwrap();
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
    let tasks = Tasks::at(crate::assistant_tasks::file::place_in(&top.join("tasks"))).with_clock(|| 1_000);
    let grants = Grants::at(super::file::place_in(&top.join("grants"))).with_clock(|| 1_000);
    World { people, tasks, grants, owner, root, top, codex: health("codex") }
}

/// The world, the stand-in agents, the switch of confinement and the settings: everything that the doors of a handoff are given.
pub(super) struct Rig {
    pub world: World,
    pub agents: Agents,
    pub held: Switch,
    pub config: Config,
}

static UNMETERED: Unmetered = Unmetered;

impl Rig {
    pub fn new(tag: &str) -> Rig {
        Rig::with(tag, Agents::new())
    }

    pub fn with(tag: &str, agents: Agents) -> Rig {
        Rig { world: world(tag), agents, held: Switch::new(), config: Config::default() }
    }

    /// What a start is made in: the agent signed in as the account that tasks are asked for.
    pub fn here(&self) -> Here<'_> {
        Here { facts: self.world.facts(), account: ACCOUNT, config: &self.config }
    }

    /// The door for the run `run` of Cursio, over the yes's of the world.
    pub fn door<'a>(&'a self, run: &'a str) -> Handoffs<'a> {
        self.door_on(&self.world.grants, run)
    }

    /// The same over another handle on the yes's (a later clock, a restart).
    pub fn door_on<'a>(&'a self, grants: &'a Grants, run: &'a str) -> Handoffs<'a> {
        Handoffs {
            tasks: &self.world.tasks,
            people: &self.world.people,
            grants,
            confinement: &self.held,
            starter: &self.agents,
            finder: &self.agents,
            spend: &UNMETERED,
            limits: Limits::default(),
            run,
        }
    }

    /// The Thread of the assistant's own conversation, by the name that the agent gave it.
    pub fn parent(&self, thread: &str) -> Caller {
        Caller { host: String::new(), agent: "claude".into(), thread: thread.into(), binding: None }
    }

    /// The assistant as it is now.
    pub fn assistant(&self) -> crate::assistants::record::Assistant {
        self.world.people.read().get(&self.world.owner).unwrap().clone()
    }
}

/// What an assistant asks to hand over, with every part of it said so that a test changes only the one it is about.
#[derive(Clone, Debug)]
pub(super) struct Wants {
    pub caller: Caller,
    pub origin: Origin,
    pub press: Option<String>,
    pub folder: PathBuf,
    pub access: Access,
    pub title: String,
    pub statement: String,
    pub passages: Vec<(String, String)>,
    pub files: Vec<String>,
}

impl Wants {
    /// A read-only task for the whole project, asked for by the press `press` from the Thread `parent-1`, that is only words.
    pub fn read(rig: &Rig, press: &str) -> Wants {
        Wants {
            caller: rig.parent("parent-1"),
            origin: Origin::OnDemand,
            press: Some(press.to_string()),
            folder: rig.world.root.clone(),
            access: Access::Read,
            title: "Check the parser".to_string(),
            statement: "Read src/parser and say whether the error handling is complete.".to_string(),
            passages: Vec::new(),
            files: Vec::new(),
        }
    }

    /// `read`, for a task that changes files.
    pub fn edit(rig: &Rig, press: &str) -> Wants {
        Wants { access: Access::Edit, ..Wants::read(rig, press) }
    }

    /// `read`, for a run of an Automation that is delivered by its name and its run, with no press.
    pub fn scheduled(rig: &Rig, automation: &str, run: &str) -> Wants {
        Wants { origin: Origin::Scheduled { automation: automation.to_string(), run: run.to_string() }, press: None, ..Wants::read(rig, "unused") }
    }

    /// Offers this to `door`, as the rig stands.
    pub fn offer(&self, rig: &Rig, door: &Handoffs<'_>) -> Result<Offer, Refused> {
        self.offer_in(door, &rig.world.owner, &rig.here())
    }

    /// Offers this to `door` for the assistant `owner`, in what `here` says about the agent and the account.
    pub fn offer_in(&self, door: &Handoffs<'_>, owner: &AssistantId, here: &Here<'_>) -> Result<Offer, Refused> {
        let passages: Vec<Passage<'_>> = self.passages.iter().map(|(source, text)| Passage { source, text }).collect();
        let files: Vec<&str> = self.files.iter().map(String::as_str).collect();
        let ask = Handoff {
            owner,
            caller: &self.caller,
            origin: &self.origin,
            press: self.press.as_deref(),
            host: "",
            folder: &self.folder,
            access: self.access,
            content: Content { title: &self.title, statement: &self.statement, passages: &passages, files: &files },
        };
        door.offer(&ask, here)
    }
}

/// A read-only handoff of the whole project, offered under the press `press`.
pub(super) fn offered(rig: &Rig, door: &Handoffs<'_>, press: &str) -> Offer {
    Wants::read(rig, press).offer(rig, door).expect("a read-only handoff is offered")
}

/// The digest of the preview that an offer showed: what a yes names.
pub(super) fn digest(offer: &Offer) -> String {
    offer.preview.as_ref().expect("a preview to show").digest().to_string()
}

/// A person's yes to what an offer showed.
pub(super) fn say_yes(rig: &Rig, door: &Handoffs<'_>, offer: &Offer) -> Result<Approved, Refused> {
    door.approve(&offer.operation, &digest(offer), &rig.here())
}

/// The Thread that a start made.
pub(super) fn thread_of(started: Result<Dispatched, Refused>) -> String {
    match started.expect("the start was made") {
        Dispatched::Started { native, .. } => native,
        other => panic!("started now, not {other:?}"),
    }
}

/// The task as its file has it.
pub(super) fn work(rig: &Rig, id: &OperationId) -> Operation {
    rig.world.tasks.read().get(id).cloned().expect("the task is in the file")
}

/// Makes the folder `root` a git repository with one commit, as a person's project is. False where git is not here (a test then says it was skipped).
pub(super) fn commit_repo(root: &Path) -> bool {
    let Some(git) = crate::disk::git() else { return false };
    let run = |args: &[&str]| {
        let mut command = std::process::Command::new(&git);
        command.current_dir(root).args(args);
        crate::testkit::git::hermetic(&mut command);
        command.output().is_ok_and(|out| out.status.success())
    };
    run(&["init", "-q", "-b", "main"])
        && std::fs::write(root.join("README.md"), "a project\n").is_ok()
        && run(&["add", "-A"])
        && run(&["-c", "user.name=test", "-c", "user.email=test@example.com", "commit", "-q", "-m", "first"])
}

/// How many working trees the repository at `root` has, the main one included.
pub(super) fn trees_of(root: &Path) -> usize {
    let git = crate::disk::git().expect("git is here where a repository was made");
    let mut command = std::process::Command::new(git);
    command.current_dir(root).args(["worktree", "list", "--porcelain"]);
    crate::testkit::git::hermetic(&mut command);
    let out = command.output().unwrap();
    String::from_utf8_lossy(&out.stdout).lines().filter(|line| line.starts_with("worktree ")).count()
}

/// The names of what is in a folder, so that a test can say nothing was added to it.
pub(super) fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}
