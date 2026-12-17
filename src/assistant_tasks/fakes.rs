//! Stand-ins for the doors of a task (`ports`), and a rig that wires them to a world of assistants and a file of tasks. No agent is started, no account is read, no network is asked and no
//! model is called: a "Thread" here is a line in a list that a look can find, say is at rest, or say is gone.

use super::book::Book;
use super::dispatch::{Dispatcher, Here};
use super::fixtures::{ACCOUNT, Case, World, case, propose, world};
use super::id::OperationId;
use super::limits::Limits;
use super::ports::{Authority, Failed, Finder, Found, Lookup, Spend, StartRequest, Started, Starter, Verdict};
use super::record::{Access, Operation};
use crate::config::Config;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// What one start was asked.
#[derive(Clone, Debug)]
pub(super) struct Seen {
    pub id: OperationId,
    pub host: String,
    pub account: String,
    pub key: String,
    pub agent: String,
    pub model: Option<String>,
    pub folder: PathBuf,
    pub access: Access,
    pub name: String,
    pub first_message: String,
}

/// What the stand-in agents answer to the next start.
#[derive(Clone, Copy, Debug)]
pub(super) enum Reply {
    /// The Thread is made and its id comes back.
    Thread,
    /// A refusal at the door: nothing is made, for certain.
    Nothing(&'static str),
    /// The request never arrived and no answer came.
    LostBefore(&'static str),
    /// The request arrived, the Thread was made, and no answer came.
    LostAfter(&'static str),
}

/// Where a stand-in Thread stands when it is looked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Standing {
    Live,
    Resting(Option<String>),
    Gone,
}

/// A Thread, with who it was started for: a look finds it only for the same task, Computer, agent and account.
struct Session {
    id: Option<OperationId>,
    key: String,
    native: String,
    standing: Standing,
    host: String,
    agent: String,
    account: String,
}

#[derive(Default)]
struct State {
    script: VecDeque<Reply>,
    sessions: Vec<Session>,
    seen: Vec<Seen>,
    blind: bool,
}

/// Agents that are stand-ins: they start Threads (`Starter`) and are looked up (`Finder`) from one list of sessions, so that what a start made is what a look finds. A start with a key that was
/// used is the same start, as the real door treats it.
pub(super) struct FakeAgents {
    host: String,
    pause: Duration,
    state: Mutex<State>,
}

impl FakeAgents {
    pub fn new() -> FakeAgents {
        FakeAgents { host: String::new(), pause: Duration::ZERO, state: Mutex::default() }
    }

    /// The same, for the Computer `host`.
    pub fn on(host: &str) -> FakeAgents {
        FakeAgents { host: host.to_string(), ..FakeAgents::new() }
    }

    /// A start that takes this long, so that two presses at one moment overlap.
    pub fn slow(self, pause: Duration) -> FakeAgents {
        FakeAgents { pause, ..self }
    }

    /// What the next starts answer, in order; once these are used every start makes its Thread.
    pub fn script(&self, replies: impl IntoIterator<Item = Reply>) {
        self.state.lock().unwrap().script.extend(replies);
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.state.lock().unwrap().seen.clone()
    }

    /// How many Threads exist.
    pub fn sessions(&self) -> usize {
        self.state.lock().unwrap().sessions.len()
    }

    /// The Thread that a start with this key made.
    pub fn native_of(&self, key: &str) -> Option<String> {
        self.state.lock().unwrap().sessions.iter().find(|session| session.key == key).map(|session| session.native.clone())
    }

    /// Where the Thread `native` stands for a look from now on.
    pub fn set(&self, native: &str, standing: Standing) {
        for session in self.state.lock().unwrap().sessions.iter_mut().filter(|session| session.native == native) {
            session.standing = standing.clone();
        }
    }

    /// The Computer cannot be asked: every look says so.
    pub fn blind(&self, on: bool) {
        self.state.lock().unwrap().blind = on;
    }

    /// A Thread that a start made without anything ever being told of it (the program stopped between the start and the note of it): the agent and account that tasks are made for.
    pub fn launched(&self, key: &str) -> String {
        let mut state = self.state.lock().unwrap();
        make(&mut state, None, key, &self.host, "codex", ACCOUNT)
    }
}

fn make(state: &mut State, id: Option<&OperationId>, key: &str, host: &str, agent: &str, account: &str) -> String {
    let native = format!("thread-{}", state.sessions.len() + 1);
    let session = Session {
        id: id.cloned(),
        key: key.to_string(),
        native: native.clone(),
        standing: Standing::Live,
        host: host.to_string(),
        agent: agent.to_string(),
        account: account.to_string(),
    };
    state.sessions.push(session);
    native
}

impl Starter for FakeAgents {
    fn computer(&self) -> &str {
        &self.host
    }

    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
        if !self.pause.is_zero() {
            std::thread::sleep(self.pause);
        }
        let mut state = self.state.lock().unwrap();
        state.seen.push(Seen {
            id: request.id.clone(),
            host: request.host.to_string(),
            account: request.account.to_string(),
            key: request.key.to_string(),
            agent: request.agent.to_string(),
            model: request.model.map(str::to_string),
            folder: request.folder.to_path_buf(),
            access: request.access,
            name: request.name.to_string(),
            first_message: request.first_message.to_string(),
        });
        if let Some(have) = state.sessions.iter().find(|session| session.key == request.key) {
            return Ok(Started { native: have.native.clone() });
        }
        let thread = |state: &mut State| make(state, Some(request.id), request.key, request.host, request.agent, request.account);
        match state.script.pop_front().unwrap_or(Reply::Thread) {
            Reply::Thread => Ok(Started { native: thread(&mut state) }),
            Reply::Nothing(why) => Err(Failed::Nothing(why.to_string())),
            Reply::LostBefore(why) => Err(Failed::Unknown(why.to_string())),
            Reply::LostAfter(why) => {
                thread(&mut state);
                Err(Failed::Unknown(why.to_string()))
            }
        }
    }
}

impl Finder for FakeAgents {
    fn find(&self, lookup: &Lookup<'_>) -> Found {
        let state = self.state.lock().unwrap();
        if state.blind {
            return Found::Unknown;
        }
        let named = |session: &&Session| lookup.key.is_some_and(|key| session.key == key) || lookup.native.is_some_and(|native| session.native == native);
        let theirs = |session: &&Session| {
            session.host == lookup.host && session.agent == lookup.agent && session.account == lookup.account && session.id.as_ref().is_none_or(|id| id == lookup.id)
        };
        let hit = state.sessions.iter().filter(theirs).find(named);
        match hit {
            Some(Session { native, standing: Standing::Live, .. }) => Found::Live { native: native.clone() },
            Some(Session { native, standing: Standing::Resting(last), .. }) => Found::Resting { native: native.clone(), last: last.clone() },
            Some(Session { standing: Standing::Gone, .. }) | None => Found::Gone,
        }
    }
}

/// An owner of grants that covers every task with one grant, or none.
pub(super) struct FakeAuthority {
    answer: Mutex<Result<String, String>>,
    /// From this check on (counting from 1) nothing is covered.
    from: Mutex<Option<(usize, String)>>,
    checks: AtomicUsize,
    spent: Mutex<Vec<(OperationId, String)>>,
}

impl FakeAuthority {
    pub fn covering(grant: &str) -> FakeAuthority {
        FakeAuthority { answer: Mutex::new(Ok(grant.to_string())), from: Mutex::default(), checks: AtomicUsize::new(0), spent: Mutex::default() }
    }

    /// From now on nothing is covered, and these are the words.
    pub fn refuse(&self, words: &str) {
        *self.answer.lock().unwrap() = Err(words.to_string());
    }

    /// From the `nth` check on (the first is 1) nothing is covered: a grant that is taken back in the middle of a start.
    pub fn refuse_from(&self, nth: usize, words: &str) {
        *self.from.lock().unwrap() = Some((nth, words.to_string()));
    }

    pub fn checks(&self) -> usize {
        self.checks.load(Ordering::SeqCst)
    }

    /// The grants that starts were made under.
    pub fn spent(&self) -> Vec<(OperationId, String)> {
        self.spent.lock().unwrap().clone()
    }
}

impl Authority for FakeAuthority {
    fn check(&self, _task: &Operation) -> Verdict {
        let nth = self.checks.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some((from, words)) = &*self.from.lock().unwrap()
            && nth >= *from
        {
            return Verdict::Refused(words.clone());
        }
        match &*self.answer.lock().unwrap() {
            Ok(grant) => Verdict::Covered { grant: grant.clone() },
            Err(words) => Verdict::Refused(words.clone()),
        }
    }

    fn spent(&self, task: &Operation, grant: &str) {
        self.spent.lock().unwrap().push((task.id.clone(), grant.to_string()));
    }
}

/// A budget that is spent, or not.
#[derive(Default)]
pub(super) struct FakeSpend(Mutex<Option<String>>);

impl FakeSpend {
    pub fn spent(&self, words: &str) {
        *self.0.lock().unwrap() = Some(words.to_string());
    }
}

impl Spend for FakeSpend {
    fn over(&self, _folder: &Path) -> Option<String> {
        self.0.lock().unwrap().clone()
    }
}

/// A world of assistants and a file of tasks, with the doors of a task wired to stand-ins.
pub(super) struct Rig {
    pub world: World,
    pub agents: FakeAgents,
    pub authority: FakeAuthority,
    pub spend: FakeSpend,
    pub config: Config,
}

impl Rig {
    pub fn new(tag: &str) -> Rig {
        Rig::with(tag, FakeAgents::new())
    }

    pub fn with(tag: &str, agents: FakeAgents) -> Rig {
        Rig { world: world(tag), agents, authority: FakeAuthority::covering("grant-1"), spend: FakeSpend::default(), config: Config::default() }
    }

    /// What a start is made in: the agent signed in as the account that tasks are asked for.
    pub fn here(&self) -> Here<'_> {
        Here { facts: self.world.facts(), account: ACCOUNT, config: &self.config }
    }

    /// The doors, for the run `run` of Cursio.
    pub fn dispatcher<'a>(&'a self, run: &'a str) -> Dispatcher<'a> {
        self.dispatcher_with(run, Limits::default())
    }

    pub fn dispatcher_with<'a>(&'a self, run: &'a str, limits: Limits) -> Dispatcher<'a> {
        Dispatcher::new(&self.world.tasks, &self.world.people, &self.agents, &self.agents, run).granting(&self.authority).metered(&self.spend).limited(limits)
    }

    /// A read-only task for the whole project, written down and nothing more.
    pub fn proposed(&self, press: &str) -> OperationId {
        propose(&self.world, &case(&self.world, press)).unwrap().id
    }

    /// The task that `case` says, written down and nothing more.
    pub fn proposed_as(&self, case: &Case) -> OperationId {
        propose(&self.world, case).unwrap().id
    }

    /// A read-only task for the whole project, written down and said yes to.
    pub fn waiting(&self, press: &str) -> OperationId {
        let id = self.proposed(press);
        self.dispatcher("run-setup").approve(&id, &self.here()).unwrap();
        id
    }

    /// `proposed_as`, and said yes to.
    pub fn waiting_as(&self, case: &Case) -> OperationId {
        let id = self.proposed_as(case);
        self.dispatcher("run-setup").approve(&id, &self.here()).unwrap();
        id
    }

    pub fn book(&self) -> Book {
        self.world.tasks.read()
    }

    pub fn op(&self, id: &OperationId) -> Operation {
        self.book().get(id).cloned().unwrap()
    }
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
