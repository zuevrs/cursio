//! Stand-ins for the doors of a task (`ports`), and a rig that wires them to a world of assistants and a file of tasks. No agent is started, no account is read, no network is asked and no
//! model is called: a "Thread" here is a line in a list that a look can find, say is at rest, or say is gone.

use super::answer::Raised;
use super::ask::{Question, Route};
use super::book::Book;
use super::dispatch::{Dispatched, Dispatcher, Here};
use super::fixtures::{ACCOUNT, Case, World, case, propose, world};
use super::id::OperationId;
use super::limits::Limits;
use super::phase::{Outcome, Phase};
use super::ports::{AnswerRequest, Authority, Failed, Finder, Found, FollowUpRequest, Lookup, Notice, Parent, Shown, Spend, StartRequest, Started, Starter, StopRequest, Verdict};
use super::record::{Access, AskKind, Caller, Kind, Link, Operation};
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

/// One message that reached a Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Message {
    pub key: String,
    pub native: String,
    pub text: String,
}

/// One answer that reached a request of a Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Given {
    pub key: String,
    pub native: String,
    pub request: String,
    pub text: String,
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
    follow_script: VecDeque<Reply>,
    stop_script: VecDeque<Reply>,
    answer_script: VecDeque<Reply>,
    /// The requests that Threads wait for an answer to: the Thread and the id it gave.
    held: Vec<(String, String)>,
    answers: Vec<Given>,
    sessions: Vec<Session>,
    seen: Vec<Seen>,
    messages: Vec<Message>,
    stops: Vec<String>,
    stop_keys: Vec<String>,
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

    /// What the next follow-up messages answer: `Thread` is "it reached the Thread".
    pub fn script_follow(&self, replies: impl IntoIterator<Item = Reply>) {
        self.state.lock().unwrap().follow_script.extend(replies);
    }

    /// What the next stops answer: `Thread` is "it stopped".
    pub fn script_stop(&self, replies: impl IntoIterator<Item = Reply>) {
        self.state.lock().unwrap().stop_script.extend(replies);
    }

    /// What the next answers answer: `Thread` is "the request has it".
    pub fn script_answer(&self, replies: impl IntoIterator<Item = Reply>) {
        self.state.lock().unwrap().answer_script.extend(replies);
    }

    /// The Thread `native` waits for an answer to its request `request`, as an agent does while a question is open.
    pub fn hold(&self, native: &str, request: &str) {
        self.state.lock().unwrap().held.push((native.to_string(), request.to_string()));
    }

    /// Whether the Thread `native` still waits for its request `request`.
    pub fn holds(&self, native: &str, request: &str) -> bool {
        self.state.lock().unwrap().held.iter().any(|(thread, asked)| thread == native && asked == request)
    }

    /// The Thread no longer waits for the request: it was answered in the Thread itself, or it gave up.
    pub fn release(&self, native: &str, request: &str) {
        self.state.lock().unwrap().held.retain(|(thread, asked)| !(thread == native && asked == request));
    }

    /// The answers that reached a request, in order.
    pub fn answers(&self) -> Vec<Given> {
        self.state.lock().unwrap().answers.clone()
    }

    /// The messages that reached a Thread, in order.
    pub fn messages(&self) -> Vec<Message> {
        self.state.lock().unwrap().messages.clone()
    }

    /// The Threads that were stopped, in order.
    pub fn stops(&self) -> Vec<String> {
        self.state.lock().unwrap().stops.clone()
    }

    /// Where the Thread `native` stands.
    pub fn standing(&self, native: &str) -> Option<Standing> {
        self.state.lock().unwrap().sessions.iter().find(|session| session.native == native).map(|session| session.standing.clone())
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

/// Whether a Thread is the one that a request names: the same Computer, agent and account, and made for the same task (a Thread that nobody told of is any task's).
fn is_for(session: &Session, host: &str, agent: &str, account: &str, id: &OperationId) -> bool {
    session.host == host && session.agent == agent && session.account == account && session.id.as_ref().is_none_or(|made_for| made_for == id)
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

    fn follow_up(&self, request: &FollowUpRequest<'_>) -> Result<(), Failed> {
        let mut state = self.state.lock().unwrap();
        if !state.sessions.iter().any(|session| session.native == request.native && is_for(session, request.host, request.agent, request.account, request.id)) {
            return Err(Failed::Nothing("there is no such Thread for this task".to_string()));
        }
        if state.messages.iter().any(|have| have.key == request.key) {
            return Ok(());
        }
        let reply = state.follow_script.pop_front().unwrap_or(Reply::Thread);
        deliver(&mut state, reply, request)
    }

    fn answer(&self, request: &AnswerRequest<'_>) -> Result<(), Failed> {
        let mut state = self.state.lock().unwrap();
        if !state.sessions.iter().any(|session| session.native == request.native && is_for(session, request.host, request.agent, request.account, request.id)) {
            return Err(Failed::Nothing("there is no such Thread for this task".to_string()));
        }
        if state.answers.iter().any(|have| have.key == request.key) {
            return Ok(());
        }
        if !state.held.iter().any(|(thread, asked)| thread == request.native && asked == request.request) {
            return Err(Failed::Nothing("the Thread does not wait for that request".to_string()));
        }
        let reply = state.answer_script.pop_front().unwrap_or(Reply::Thread);
        give(&mut state, reply, request)
    }

    fn stop(&self, request: &StopRequest<'_>) -> Result<(), Failed> {
        let mut state = self.state.lock().unwrap();
        if !state.sessions.iter().any(|session| session.native == request.native && is_for(session, request.host, request.agent, request.account, request.id)) {
            return Err(Failed::Nothing("there is no such Thread for this task".to_string()));
        }
        if state.stop_keys.iter().any(|have| have == request.key) {
            return Ok(());
        }
        let reply = state.stop_script.pop_front().unwrap_or(Reply::Thread);
        halt(&mut state, reply, request)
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

/// What a message to a Thread comes to when the answer is `reply`: it reached the Thread, which then works on it, or not.
fn deliver(state: &mut State, reply: Reply, request: &FollowUpRequest<'_>) -> Result<(), Failed> {
    let reach = |state: &mut State| {
        state.messages.push(Message { key: request.key.to_string(), native: request.native.to_string(), text: request.message.to_string() });
        for session in state.sessions.iter_mut().filter(|session| session.native == request.native) {
            session.standing = Standing::Live;
        }
    };
    match reply {
        Reply::Thread => {
            reach(state);
            Ok(())
        }
        Reply::Nothing(why) => Err(Failed::Nothing(why.to_string())),
        Reply::LostBefore(why) => Err(Failed::Unknown(why.to_string())),
        Reply::LostAfter(why) => {
            reach(state);
            Err(Failed::Unknown(why.to_string()))
        }
    }
}

/// What an answer to a request comes to when the answer of the door is `reply`: the request has it and is no longer waited for, or not.
fn give(state: &mut State, reply: Reply, request: &AnswerRequest<'_>) -> Result<(), Failed> {
    let reach = |state: &mut State| {
        state.answers.push(Given { key: request.key.to_string(), native: request.native.to_string(), request: request.request.to_string(), text: request.text.to_string() });
        state.held.retain(|(thread, asked)| !(thread == request.native && asked == request.request));
    };
    match reply {
        Reply::Thread => {
            reach(state);
            Ok(())
        }
        Reply::Nothing(why) => Err(Failed::Nothing(why.to_string())),
        Reply::LostBefore(why) => Err(Failed::Unknown(why.to_string())),
        Reply::LostAfter(why) => {
            reach(state);
            Err(Failed::Unknown(why.to_string()))
        }
    }
}

/// What a stop comes to when the answer is `reply`: only the Thread that was named is at rest after it.
fn halt(state: &mut State, reply: Reply, request: &StopRequest<'_>) -> Result<(), Failed> {
    let stop = |state: &mut State| {
        state.stops.push(request.native.to_string());
        state.stop_keys.push(request.key.to_string());
        for session in state.sessions.iter_mut().filter(|session| session.native == request.native) {
            session.standing = Standing::Resting(Some("stopped part of the way".to_string()));
        }
    };
    match reply {
        Reply::Thread => {
            stop(state);
            Ok(())
        }
        Reply::Nothing(why) => Err(Failed::Nothing(why.to_string())),
        Reply::LostBefore(why) => Err(Failed::Unknown(why.to_string())),
        Reply::LostAfter(why) => {
            stop(state);
            Err(Failed::Unknown(why.to_string()))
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
        let theirs = |session: &&Session| is_for(session, lookup.host, lookup.agent, lookup.account, lookup.id);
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

/// One notice that reached a conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Heard {
    /// The conversation, by the name its agent gave it.
    pub to: String,
    pub task: OperationId,
    pub title: String,
    pub key: String,
    pub kind: Kind,
    pub text: String,
    pub cut: bool,
    pub link: Link,
    pub receipt: String,
}

#[derive(Default)]
struct ParentState {
    closed: Vec<String>,
    blind: bool,
    refusals: usize,
    script: VecDeque<Reply>,
    heard: Vec<Heard>,
}

/// Conversations that are stand-ins: open until one is closed, each noticed by key (a second notice with the same key is the first), and able to say whether it has a notice.
pub(super) struct FakeParent {
    state: Mutex<ParentState>,
}

impl FakeParent {
    pub fn new() -> FakeParent {
        FakeParent { state: Mutex::default() }
    }

    /// The conversation `thread` is closed from now on (or open again): a notice for it is refused for certain while it is.
    pub fn close(&self, thread: &str, closed: bool) {
        let mut state = self.state.lock().unwrap();
        state.closed.retain(|have| have != thread);
        if closed {
            state.closed.push(thread.to_string());
        }
    }

    /// How many notices were refused because their conversation was closed.
    pub fn refusals(&self) -> usize {
        self.state.lock().unwrap().refusals
    }

    /// Asking whether a conversation has a notice cannot be answered.
    pub fn blind(&self, on: bool) {
        self.state.lock().unwrap().blind = on;
    }

    /// What the next notices answer, in order: `Thread` is "the conversation has it".
    pub fn script(&self, replies: impl IntoIterator<Item = Reply>) {
        self.state.lock().unwrap().script.extend(replies);
    }

    /// The notices that reached a conversation, in order.
    pub fn heard(&self) -> Vec<Heard> {
        self.state.lock().unwrap().heard.clone()
    }
}

impl Parent for FakeParent {
    fn tell(&self, notice: &Notice<'_>) -> Result<String, Failed> {
        let mut state = self.state.lock().unwrap();
        if let Some(have) = state.heard.iter().find(|have| have.key == notice.key && have.to == notice.to.thread) {
            return Ok(have.receipt.clone());
        }
        if state.closed.contains(&notice.to.thread) {
            state.refusals += 1;
            return Err(Failed::Nothing("the conversation is closed".to_string()));
        }
        let reach = |state: &mut ParentState| {
            let receipt = format!("seen-{}", state.heard.len() + 1);
            state.heard.push(Heard {
                to: notice.to.thread.clone(),
                task: notice.task.clone(),
                title: notice.title.to_string(),
                key: notice.key.to_string(),
                kind: notice.kind,
                text: notice.text.to_string(),
                cut: notice.cut,
                link: notice.link.clone(),
                receipt: receipt.clone(),
            });
            receipt
        };
        match state.script.pop_front().unwrap_or(Reply::Thread) {
            Reply::Thread => Ok(reach(&mut state)),
            Reply::Nothing(why) => Err(Failed::Nothing(why.to_string())),
            Reply::LostBefore(why) => Err(Failed::Unknown(why.to_string())),
            Reply::LostAfter(why) => {
                reach(&mut state);
                Err(Failed::Unknown(why.to_string()))
            }
        }
    }

    fn shown(&self, to: &Caller, key: &str) -> Shown {
        let state = self.state.lock().unwrap();
        if state.blind {
            return Shown::Unknown;
        }
        match state.heard.iter().find(|have| have.key == key && have.to == to.thread) {
            Some(have) => Shown::Has { receipt: have.receipt.clone() },
            None => Shown::Hasnt,
        }
    }
}

/// A world of assistants and a file of tasks, with the doors of a task wired to stand-ins.
pub(super) struct Rig {
    pub world: World,
    pub agents: FakeAgents,
    pub authority: FakeAuthority,
    pub spend: FakeSpend,
    pub parent: FakeParent,
    pub config: Config,
}

impl Rig {
    pub fn new(tag: &str) -> Rig {
        Rig::with(tag, FakeAgents::new())
    }

    pub fn with(tag: &str, agents: FakeAgents) -> Rig {
        Rig { world: world(tag), agents, authority: FakeAuthority::covering("grant-1"), spend: FakeSpend::default(), parent: FakeParent::new(), config: Config::default() }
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
        Dispatcher::new(&self.world.tasks, &self.world.people, &self.agents, &self.agents, run).granting(&self.authority).metered(&self.spend).reporting_to(&self.parent).limited(limits)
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

    /// A read-only task for the whole project, said yes to and started: the task and the Thread it has.
    pub fn running(&self, press: &str) -> (OperationId, String) {
        let id = self.waiting(press);
        match self.dispatcher("run-a").dispatch(&id, &self.here()).unwrap() {
            Dispatched::Started { native, .. } => (id, native),
            other => panic!("a task that waits is started now, not {other:?}"),
        }
    }

    /// The Thread `native` of a task asks a question (`kind`) with the request id `request`: the Thread waits for it, and the task is told. Says where it is shown.
    pub fn asking(&self, native: &str, request: &str, kind: AskKind) -> Route {
        self.agents.hold(native, request);
        let from = Link { host: String::new(), agent: "codex".to_string(), thread: native.to_string() };
        let ask = Question { request, text: "Which of the two parsers do you mean?", kind, until: None };
        match self.dispatcher("run-a").asked(&from, &ask).unwrap() {
            Raised::New(route) | Raised::Again(route) => route,
        }
    }

    /// `proposed_as`, and said yes to.
    pub fn waiting_as(&self, case: &Case) -> OperationId {
        let id = self.proposed_as(case);
        self.dispatcher("run-setup").approve(&id, &self.here()).unwrap();
        id
    }

    /// The task ended with `outcome`, as it will when its Thread says it is done (what makes it so is another part): where a test of what happens to a task that is over begins.
    pub fn ended(&self, id: &OperationId, outcome: Outcome) {
        self.world
            .tasks
            .change(|book, now| {
                let at = book.slot(id)?;
                book.go(at, Phase::Ended, "ended", now)?.outcome = Some(outcome);
                Ok(())
            })
            .unwrap();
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

/// The names of what is in a folder, so that a test can say nothing was added to it.
pub(super) fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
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
