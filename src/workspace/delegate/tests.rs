//! Work that an assistant hands to another agent, as the window carries it (`workspace/delegate.rs`, `chat_ui/delegate.rs`): the card that a proposal makes over the field of the assistant's Thread and
//! that nothing starts under, the press that begins the work once, what a rule that a person made does and what it never does for a spoken request, a yes that was given for something that is not
//! what stands now, and what is told back when the work ends. A real window of GPUI's test platform; the assistants, the tasks and the yes's are kept in files of the test's own; the agents that do
//! the work are stand-ins that write down what they were asked (`Wires`), so that no agent is started, no account is read and nothing is sent anywhere.

use super::super::assistants_tests::{tie, with};
use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::limit_continue_window_tests::own;
use super::super::popover_kit::{click, press_chip, spots, window};
use super::*;
use crate::assistant_grants::record::By;
use crate::assistant_tasks::phase::Outcome;
use crate::assistants::record::Draft;
use crate::chat::{Event, How, Item};
use crate::chat_ui::{ChatEvent, ChatView};
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::testkit::assistants::{health, of_project, place, seat, signed_in, store_at};
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

mod personality_tests;
mod assistant_page;
mod background;
mod evidence;
mod late_turn;
mod next_question;
mod owed;
mod recheck;
mod withdraw;
mod spoken_turn;
mod spoken;
mod spoken_news;
mod restored;
mod reopened;
mod memory;
mod chosen;
mod copy_scope;
mod left_out;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const MINE: PaneId = 9881;
const CHILD: PaneId = 9882;
const SECOND: PaneId = 9883;
const OTHER: PaneId = 9884;

/// The agents of the window: the one the assistant talks with, the one that does its work, and one that is not here.
const AGENTS: [(&str, &str); 3] = [("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE), ("Gemini CLI", "no-such-agent-delegate-71c4")];

/// One start as the stand-in agent was asked for it.
#[derive(Clone, Debug)]
struct Began {
    key: String,
    agent: String,
    model: Option<String>,
    folder: PathBuf,
    access: Access,
    name: String,
    first_message: String,
    native: String,
}

/// One result as the Thread that handed the work out was told.
#[derive(Clone, Debug)]
struct Told {
    title: String,
    kind: ReportKind,
    text: String,
}

#[derive(Default)]
struct Inside {
    begun: Vec<Began>,
    told: Vec<Told>,
    stopped: Vec<String>,
}

/// The doors of the work, with agents that are lines in a list: a start makes the Thread `child-N` and says so, the same key again is the same start, and what is told is kept.
#[derive(Default)]
struct Wires {
    inside: Mutex<Inside>,
    delay_stop: bool,
}

impl Wires {
    fn begun(&self) -> Vec<Began> {
        lock(&self.inside).begun.clone()
    }

    fn told(&self) -> Vec<Told> {
        lock(&self.inside).told.clone()
    }

    fn stopped(&self) -> Vec<String> {
        lock(&self.inside).stopped.clone()
    }
}

impl Starter for Wires {
    fn computer(&self) -> &str {
        ""
    }

    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
        let mut inside = lock(&self.inside);
        if let Some(have) = inside.begun.iter().find(|one| one.key == request.key) {
            return Ok(Started { native: have.native.clone() });
        }
        let native = format!("child-{}", inside.begun.len() + 1);
        inside.begun.push(Began {
            key: request.key.to_string(),
            agent: request.agent.to_string(),
            model: request.model.map(str::to_string),
            folder: request.folder.to_path_buf(),
            access: request.access,
            name: request.name.to_string(),
            first_message: request.first_message.to_string(),
            native: native.clone(),
        });
        Ok(Started { native })
    }

    fn stop(&self, request: &StopRequest<'_>) -> Result<(), Failed> {
        lock(&self.inside).stopped.push(request.native.to_string());
        if self.delay_stop {
            return Err(Failed::Unknown("Still waiting for the window".into()));
        }
        Ok(())
    }
}

impl Parent for Wires {
    fn tell(&self, notice: &Notice<'_>) -> Result<String, Failed> {
        let mut inside = lock(&self.inside);
        inside.told.push(Told { title: notice.title.to_string(), kind: notice.kind, text: notice.text.to_string() });
        Ok(format!("row-{}", inside.told.len()))
    }
}

impl Finder for Wires {
    fn find(&self, _lookup: &Lookup<'_>) -> Found {
        Found::Unknown
    }
}

impl Spend for Wires {
    fn over(&self, _folder: &Path) -> Option<String> {
        None
    }
}

/// What a test holds while its window is open.
struct World {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    ws: Entity<Workspace>,
    _home: TestHome,
    stores: Stores,
    wires: Arc<Wires>,
    root: PathBuf,
    tag: String,
}

impl World {
    fn session(&self) -> String {
        format!("{}-thread", self.tag)
    }
}

/// A window with the Thread of Mira, an assistant of a Project that talks with Claude Code and has Codex do its work, and a Thread of Codex behind it for each of the first two tasks (`child-1`,
/// `child-2`), and another Thread that is no assistant's. The doors of the work are `Wires`, and Codex is installed and signed in.
fn world(cx: &mut TestAppContext, tag: &str) -> World {
    world_with(cx, tag, seat("codex"))
}

/// `world`, with the seat that does Mira's work given: the agent, and the model that a person chose for it.
fn world_with(cx: &mut TestAppContext, tag: &str, works: crate::assistants::record::Seat) -> World {
    let home = TestHome::new(tag);
    let root = crate::os_fs::canonical(home.project()).expect("the project is there");
    std::fs::create_dir_all(root.join("src")).expect("a folder");
    std::fs::write(root.join("src/parser.rs"), "fn parse() {}\n").expect("a file");
    std::fs::write(root.join(".env"), "TOKEN=hunter2-never-sent\n").expect("a file");
    let people = store_at(&place(tag));
    let mira = people.create(Draft { talks: seat("claude"), works: Some(works), ..of_project("Mira", &root.to_string_lossy()) }).expect("Mira is made");
    let session = format!("{tag}-thread");
    tie(&people, &mira, &root, "claude", &session);
    let folder = crate::testkit::scratch::fresh(&format!("delegate-{tag}"));
    let stores = Stores { people: people.clone(), tasks: Tasks::at(folder.join("tasks.json")), grants: Grants::at(folder.join("grants.json")) };
    let wires = Arc::new(Wires::default());
    let (guard, handle, ws) = window(cx, {
        let (stores, wires, root, people) = (stores.clone(), wires.clone(), root.clone(), people.clone());
        move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.builtin_agents = Some(false);
            ws.config.own_acp = AGENTS.iter().map(|(name, command)| own(name, command)).collect();
            ws.projects.recents = projects::Recents::new(&[]);
            ws.projects.agents = Default::default();
            ws.assistants.store = people;
            ws.delegate.stores = stores;
            ws.delegate.doors = Some(wires);
            ws.delegate.health = Some(health("codex", signed_in()));
            for (at, pane) in [MINE, CHILD, SECOND, OTHER].into_iter().enumerate() {
                tab_of(&mut ws, &[pane], &format!("thread-{at}"), window, cx);
                ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone()));
            }
            ws.active = 0;
            ws
        }
    });
    for (pane, who, name) in [(MINE, "Claude Code", session.clone()), (CHILD, "Codex", "child-1".to_string()), (SECOND, "Codex", "child-2".to_string()), (OTHER, "Claude Code", format!("{tag}-other"))] {
        let hello = Event::Hello { who: who.into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(name) };
        cx.update(|cx| {
            let terminal = ws.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, hello], cx));
        });
    }
    settle(cx, handle);
    assert!(cx.update(|cx| ws.read(cx).panes[&MINE].shows_chat()), "the pane shows a Thread");
    World { _guard: guard, handle, ws, _home: home, stores, wires, root, tag: tag.to_string() }
}

/// A task card belongs to the conversation. Begin there by taking the same route as the person.
fn open_mira(cx: &mut TestAppContext, world: &World) {
    click(cx, world.handle, "assistant-space-open-thread", "assistant-space-open-thread");
    settle(cx, world.handle);
    settle(cx, world.handle);
    let chat = chat_of(cx, world, MINE);
    assert!(cx.update(|cx| chat.read(cx).space_view().away));
    assert!(world.wires.begun().is_empty());
}

/// What the assistant asks to hand over: some words, a passage it picked out of the Thread, and a file of the project to read. `more` adds what a person may not let go (a file that holds secrets).
fn proposal(title: &str, more: &[&str]) -> Proposal {
    let mut files = vec!["src/parser.rs".to_string()];
    files.extend(more.iter().map(|path| path.to_string()));
    Proposal {
        title: title.to_string(),
        statement: "Run the parser on the odd inputs and say which of them it cannot read.".to_string(),
        passages: vec![("the failing log".to_string(), "unexpected token at line 4\nunexpected token at line 9".to_string())],
        files,
        access: Access::Read,
        folder: None,
        press: None,
        spoken: false,
    }
}

fn propose(cx: &mut TestAppContext, world: &World, proposal: Proposal) -> Result<Proposed, String> {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_propose(MINE, proposal, window, cx))
}

fn chat_of(cx: &mut TestAppContext, world: &World, pane: PaneId) -> Entity<ChatView> {
    cx.update(|cx| world.ws.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread"))
}

/// The card that stands over the field of Mira's Thread, as the Thread reads it from the window.
fn card(cx: &mut TestAppContext, world: &World) -> Option<DelegateOffer> {
    let chat = chat_of(cx, world, MINE);
    cx.update(|cx| chat.read(cx).delegate_shown(cx))
}

/// The Thread tells the window what a press on a control of its card tells it.
fn press(cx: &mut TestAppContext, world: &World, act: DelegateAct) {
    let chat = chat_of(cx, world, MINE);
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(ChatEvent::Delegate(act))));
    settle(cx, world.handle);
    settle(cx, world.handle);
}

/// Says yes to the card that stands, as its button does.
fn yes(cx: &mut TestAppContext, world: &World) -> DelegateOffer {
    let offer = card(cx, world).expect("a card stands");
    press(cx, world, DelegateAct::Approve { key: offer.key.clone(), op: offer.op.clone(), digest: offer.digest.clone() });
    offer
}

/// The names of the controls of the cards that the last frames drew.
fn drawn(cx: &mut TestAppContext, world: &World) -> Vec<String> {
    spots(cx, world.handle, "chat-delegate").into_keys().collect()
}

fn items_of(cx: &mut TestAppContext, world: &World, pane: PaneId) -> Vec<Item> {
    cx.update(|cx| world.ws.read(cx).panes[&pane].terminal.read(cx).chat().map(|log| log.items.clone()).unwrap_or_default())
}

fn task_of(world: &World, op: &str) -> crate::assistant_tasks::record::Operation {
    let id = OperationId::try_from(op.to_string()).expect("the id of a task");
    world.stores.tasks.read().get(&id).cloned().expect("the task is kept")
}

/// The Thread of a Codex that was begun for the task `op`, as the records name it.
fn link_of(world: &World, op: &str) -> Link {
    let task = task_of(world, op);
    Link { host: task.host.clone(), agent: task.executor.agent.clone(), thread: task.child.as_ref().expect("a Thread was begun").native.clone() }
}

fn tasks_kept(world: &World) -> usize {
    world.stores.tasks.read().all().len()
}

/// What a test of the shell needs of a window that hands work over (`shell/call/tests/handover.rs`, where a conversation is on in the Thread of an assistant): the records are files of the test's own, the
/// agents that do the work are `Wires` (nothing is begun and nothing is sent anywhere) and Codex is installed and signed in.
impl Workspace {
    pub(crate) fn delegate_on_records_for_test(&mut self) {
        let people = store_at(&place("shell-hand"));
        let folder = crate::testkit::scratch::fresh("delegate-shell-hand");
        self.assistants.store = people.clone();
        self.delegate.stores = Stores { people, tasks: Tasks::at(folder.join("tasks.json")), grants: Grants::at(folder.join("grants.json")) };
        self.delegate.doors = Some(Arc::new(Wires::default()));
        self.delegate.health = Some(health("codex", signed_in()));
    }

    /// The Thread in `pane` is the Thread of the assistant `name` of the Project at `root` (a folder that is there, as the disk names it): it talks with Claude Code and has Codex do its work, with the model that a
    /// person chose for it, if one was.
    pub(crate) fn assistant_thread_for_test(&mut self, pane: PaneId, name: &str, root: &Path, model: Option<&str>, cx: &mut Context<Self>) {
        let session = self.panes[&pane].terminal.read(cx).session().expect("the Thread has said its conversation").to_string();
        let people = self.delegate.stores.people.clone();
        let works = crate::assistants::record::Seat { model: model.map(str::to_string), ..seat("codex") };
        let id = people.create(Draft { talks: seat("claude"), works: Some(works), ..of_project(name, &root.to_string_lossy()) }).expect("the assistant is made");
        tie(&people, &id, root, "claude", &session);
        self.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(root.to_path_buf()));
    }

    /// Every task that the records hold, oldest first.
    pub(crate) fn delegate_tasks_for_test(&self) -> Vec<crate::assistant_tasks::record::Operation> {
        self.delegate.stores.tasks.read().all().iter().cloned().collect()
    }

    /// Every yes that the records hold, oldest first: for which task, whose it is (`Grant::by`) and where it stands.
    pub(crate) fn delegate_grants_for_test(&self) -> Vec<crate::assistant_grants::record::Grant> {
        self.delegate.stores.grants.read().grants().to_vec()
    }

    /// What `cursio assistant status` says of the task `op`: it reads the records that this window keeps, as the command does from the file.
    pub(crate) fn delegate_status_for_test(&self, op: &str) -> Result<crate::assistant_hand::Status, String> {
        crate::assistant_hand::status_of(&self.delegate.stores.tasks, op)
    }

    /// The Thread of the task `op` asks `words` and waits for a person to answer, as the look at that Thread finds it (`delegate_look_after`) and the records are told (`delegate_report`).
    pub(crate) fn delegate_asked_for_test(&mut self, op: &str, request: &str, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = OperationId::try_from(op.to_string()).expect("the id of a task");
        let Some(task) = self.delegate.stores.tasks.read().get(&id).cloned() else { return };
        let Some(child) = task.child.as_ref() else { return };
        let link = Link { host: task.host.clone(), agent: task.executor.agent.clone(), thread: child.native.clone() };
        self.delegate_report(vec![(link, DelegateEvent::Asked { request: request.to_string(), words: words.to_string() })], window, cx);
    }

    /// The end of the task `op` is told to the Thread that handed it out, as the door of the window tells it (`delegate_tell_here`): one row there for each `key`, and the same key again is that row.
    pub(crate) fn delegate_told_for_test(&mut self, op: &str, key: &str, text: &str, cx: &mut Context<Self>) -> Result<String, Failed> {
        let id = OperationId::try_from(op.to_string()).expect("the id of a task");
        let task = self.delegate.stores.tasks.read().get(&id).cloned().expect("the task is kept");
        // Some callers label notices independently. Repeated labels for one
        // operation denote the same round even after a different notice.
        let labels = self.delegate.notice_rounds.entry(op.to_string()).or_default();
        let round = if key == id.report_key(task.round + 1) {
            task.round + 1
        } else if let Some(at) = labels.iter().position(|label| label == key) {
            task.round + at as u32
        } else {
            labels.push(key.to_string());
            task.round + labels.len() as u32 - 1
        };
        self.tell_round_for_test(op, round, text, ReportKind::Result, cx)
    }

    /// The dispatcher writes the round before it calls the door. Give the door
    /// that snapshot without changing what the next restart will read.
    fn tell_round_for_test(&mut self, op: &str, round: u32, text: &str, kind: ReportKind, cx: &mut Context<Self>) -> Result<String, Failed> {
        let mut operations = self.delegate_tasks_for_test();
        let task = operations.iter_mut().find(|task| task.id.as_str() == op).expect("a saved task");
        task.round = round;
        task.phase = Phase::Ended;
        task.outcome = Some(if kind == ReportKind::Result { Outcome::Done } else { Outcome::Blocked });
        task.report = Some(crate::assistant_tasks::record::Report {
            kind, text: text.to_string(), at: self.delegate.stores.tasks.now(), cut: false,
            link: Link {
                host: task.host.clone(), agent: task.executor.agent.clone(),
                thread: task.child.as_ref().expect("a started task").native.clone(),
            },
        });
        let file = crate::testkit::scratch::fresh("delegate-notice").join("tasks.json");
        let doc = serde_json::json!({ "version": 1, "operations": operations });
        std::fs::write(&file, doc.to_string()).expect("the notice is persisted");
        let original = std::mem::replace(&mut self.delegate.stores.tasks, Tasks::at(file));
        let result = self.delegate_row_for_test(op, cx);
        self.delegate.stores.tasks = original;
        result
    }

    /// The Thread of the task `op` ends its turn well and says `words`, as the look at that Thread finds it (`delegate_look_after`) and the records are told (`delegate_report`): the result is kept, and the
    /// Thread that handed the task out is told it through the doors, which here only write it down.
    pub(crate) fn delegate_ended_for_test(&mut self, op: &str, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = OperationId::try_from(op.to_string()).expect("the id of a task");
        let Some(task) = self.delegate.stores.tasks.read().get(&id).cloned() else { return };
        let Some(child) = task.child.as_ref() else { return };
        let link = Link { host: task.host.clone(), agent: task.executor.agent.clone(), thread: child.native.clone() };
        self.delegate_report(vec![(link, DelegateEvent::Ended { key: id.report_key(task.round), how: Ending::Done, words: words.to_string() })], window, cx);
    }

    /// The result that the records keep of the task `op`, as the window's door shows it in the Thread that handed the task out (`delegate_tell_here`): under the key that a notice of it has (`OperationId::report_key`),
    /// which is what the same notice that comes again is known by.
    pub(crate) fn delegate_row_for_test(&mut self, op: &str, cx: &mut Context<Self>) -> Result<String, Failed> {
        let id = OperationId::try_from(op.to_string()).expect("the id of a task");
        let task = self.delegate.stores.tasks.read().get(&id).cloned().expect("the task is kept");
        let report = task.report.clone().expect("the task has a result");
        let job = TellJob {
            to: task.caller.clone(),
            task: id.clone(),
            title: task.title.clone(),
            key: id.report_key(task.round),
            kind: report.kind,
            text: report.text,
            cut: report.cut,
            link: report.link,
        };
        self.delegate_tell_here(&job, cx)
    }
}

/// What the agent of a Thread says, as a session would tell the Thread.
fn hears(cx: &mut TestAppContext, world: &World, pane: PaneId, events: &[Event]) {
    let terminal = cx.update(|cx| world.ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(events, cx)));
    settle(cx, world.handle);
}

fn set_codex(cx: &mut TestAppContext, world: &World, found: crate::agents_health::Found) {
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.delegate.health = Some(health("codex", found))));
}

#[gpui_kit::test]
fn a_proposal_makes_a_card_over_the_field_and_starts_nothing(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-card");
    open_mira(cx, &world);
    let before = items_of(cx, &world, MINE).len();
    let proposed = propose(cx, &world, proposal("Check the parser", &[".env"])).expect("the proposal is taken");
    let Proposed::Asked { op } = proposed else { panic!("a card waits for a person: {proposed:?}") };
    settle(cx, world.handle);

    let offer = card(cx, &world).expect("the card stands over the field of the Thread that asked");
    assert_eq!((offer.recipient.as_str(), offer.agent.as_str(), offer.op.as_str()), ("Mira", "Codex", op.as_str()), "who answers for the work, who does it, and which task the card is for");
    assert!(!offer.edits && !offer.spoken, "a task that only reads, asked for in writing");
    assert_eq!(offer.pieces.iter().map(|piece| piece.label.as_str()).collect::<Vec<_>>(), ["the failing log", "src/parser.rs"], "the passage and the file that go along, each one a row of the card");
    assert!(offer.left_out.iter().any(|(what, _)| what == "file .env"), "the file that holds secrets does not go, and the card says so: {:?}", offer.left_out);

    let task = task_of(&world, &op);
    assert_eq!(task.phase, Phase::Proposed, "the task is written down as asked, not begun");
    assert!(world.wires.begun().is_empty(), "nothing was started by the proposal");
    let grants = world.stores.grants.read();
    assert!(grants.grants().iter().all(|grant| grant.state == GrantState::Offered), "a preview waits for a yes, and no yes was given");
    drop(grants);
    assert_eq!(items_of(cx, &world, MINE).len(), before, "the Thread has no new row: the card is over the field and no message was sent");
    let seen = drawn(cx, &world);
    for name in ["chat-delegate", "chat-delegate-go", "chat-delegate-later", "chat-delegate-details"] {
        assert!(seen.iter().any(|one| one == name), "{name} is drawn: {seen:?}");
    }
    assert!(!seen.iter().any(|one| one.starts_with("chat-delegate-part-")), "what goes along is shown only where it is asked for: {seen:?}");
    assert!(world.wires.begun().is_empty(), "looking started nothing");

    let other = cx.update(|cx| world.ws.read(cx).delegation_of(OTHER, cx));
    assert!(other.offers.is_empty(), "the Thread of no assistant is offered nothing");
}

#[gpui_kit::test]
fn what_goes_along_is_shown_only_where_it_is_asked_for_and_a_part_can_be_left_out_and_put_back(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-parts");
    open_mira(cx, &world);
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    click(cx, world.handle, "chat-delegate", "chat-delegate-details");
    let seen = drawn(cx, &world);
    for name in ["chat-delegate-part-task", "chat-delegate-part-p0", "chat-delegate-part-f0", "chat-delegate-leave-p0", "chat-delegate-leave-f0", "chat-delegate-no"] {
        assert!(seen.iter().any(|one| one == name), "{name} is drawn where the parts are shown: {seen:?}");
    }
    let first = card(cx, &world).expect("a card");

    press(cx, &world, DelegateAct::Choose { key: first.key.clone(), piece: "p0".to_string(), out: true });
    let second = card(cx, &world).expect("the card stands again, made from what is chosen");
    assert_eq!(second.key, first.key, "it is the same card");
    assert_ne!(second.op, first.op, "the preview that was said yes to is not the one that was shown: it is made again, and the old one is taken back");
    assert!(second.pieces.iter().any(|piece| piece.id == "p0" && piece.out), "the passage is still a row of the card, left out");
    assert_eq!(task_of(&world, &first.op).phase, Phase::Ended, "the task of the old preview is over");
    assert!(world.wires.begun().is_empty(), "no start came of leaving something out");

    press(cx, &world, DelegateAct::Choose { key: second.key.clone(), piece: "p0".to_string(), out: false });
    let third = card(cx, &world).expect("the card stands again");
    assert!(third.pieces.iter().all(|piece| !piece.out), "put back, it is part of the preview again");

    yes(cx, &world);
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 1, "one start");
    assert!(begun[0].first_message.contains("unexpected token at line 4"), "the passage that was put back went along: {}", begun[0].first_message);
}

#[gpui_kit::test]
fn a_yes_begins_the_work_once_in_the_agent_and_the_folder_that_the_card_named(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-yes");
    propose(cx, &world, proposal("Check the parser", &[".env"])).expect("the proposal is taken");
    settle(cx, world.handle);
    let offer = yes(cx, &world);

    let begun = world.wires.begun();
    assert_eq!(begun.len(), 1, "one start");
    let one = &begun[0];
    assert_eq!((one.agent.as_str(), one.access, one.folder.as_path()), ("codex", Access::Read, world.root.as_path()), "the agent, the right and the folder that the card named");
    assert_eq!(one.model, None, "no model that nobody chose");
    assert_eq!(one.name, "Check the parser", "the Thread of the work is called what the work is");
    assert!(one.first_message.contains("Run the parser on the odd inputs") && one.first_message.contains("unexpected token at line 9") && one.first_message.contains("src/parser.rs"), "{}", one.first_message);
    assert!(!one.first_message.contains("hunter2-never-sent"), "what a secret holds never goes: {}", one.first_message);

    let task = task_of(&world, &offer.op);
    assert_eq!(task.phase, Phase::Running, "the task runs in the Thread that was made");
    assert_eq!(task.child.as_ref().map(|child| child.native.as_str()), Some("child-1"));
    let grants = world.stores.grants.read();
    let given = grants.grants().iter().find(|grant| grant.operation.to_string() == offer.op).expect("the yes is kept");
    assert_eq!(given.by, Some(By::Person), "the yes is a person's: no rule gave it");
    drop(grants);

    // The same press again, the same card pressed twice: no second Thread.
    press(cx, &world, DelegateAct::Approve { key: offer.key.clone(), op: offer.op.clone(), digest: offer.digest.clone() });
    assert_eq!(world.wires.begun().len(), 1, "a press that is made again does not start the work again");
    assert_eq!(tasks_kept(&world), 1, "and makes no second task");
    assert!(card(cx, &world).map_or(true, |now| now.op != offer.op), "the card of a task that was begun is gone");
}

#[gpui_kit::test]
fn not_handing_over_takes_the_task_back_and_leaves_the_draft_and_the_thread_as_they_were(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-no");
    let before = items_of(cx, &world, MINE).len();
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    let offer = card(cx, &world).expect("a card");
    press(cx, &world, DelegateAct::Decline { key: offer.key.clone(), op: offer.op.clone() });

    assert!(card(cx, &world).is_none(), "the card is gone");
    assert!(world.wires.begun().is_empty(), "nothing was started");
    let task = task_of(&world, &offer.op);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "the task is taken back, and it says so");
    assert_eq!(crate::assistant_hand::standing(task.phase, task.outcome), "withdrawn");
    assert_eq!(items_of(cx, &world, MINE).len(), before, "the Thread has no new row");
}

#[gpui_kit::test]
fn putting_a_card_away_leaves_the_offer_asked_for_and_the_card_of_the_agents_brings_it_back(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-later");
    open_mira(cx, &world);
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    assert!(drawn(cx, &world).iter().any(|one| one == "chat-delegate"), "the card stands");
    let op = world.stores.tasks.read().all()[0].id.to_string();

    click(cx, world.handle, "chat-delegate", "chat-delegate-later");
    let seen = drawn(cx, &world);
    assert!(!seen.iter().any(|one| one == "chat-delegate"), "the card is put away: {seen:?}");
    assert_eq!(task_of(&world, &op).phase, Phase::Proposed, "the offer stands, undecided");
    assert!(world.wires.begun().is_empty(), "putting it away hands nothing over");

    // The chip of the agents appears for what waits, and its card has a row for it with the way back.
    press_chip(cx, world.handle, "chat-foot-chip-agents");
    let seen = drawn(cx, &world);
    for name in ["chat-delegate-tray", "chat-delegate-tray-0", "chat-delegate-show-0"] {
        assert!(seen.iter().any(|one| one == name), "{name} is drawn in the card of the agents: {seen:?}");
    }
    click(cx, world.handle, "chat-delegate", "chat-delegate-show-0");
    let seen = drawn(cx, &world);
    assert!(seen.iter().any(|one| one == "chat-delegate"), "asked for again, the card stands as it did: {seen:?}");
    assert!(world.wires.begun().is_empty(), "and nothing was handed over by looking");
}

#[gpui_kit::test]
fn escape_puts_the_card_away_for_later_and_decides_nothing(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-escape");
    open_mira(cx, &world);
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    assert!(drawn(cx, &world).iter().any(|one| one == "chat-delegate"), "the card stands");
    cx.simulate_keystrokes(world.handle, "escape");
    settle(cx, world.handle);
    let seen = drawn(cx, &world);
    assert!(!seen.iter().any(|one| one == "chat-delegate"), "Escape puts the card away: {seen:?}");
    let op = world.stores.tasks.read().all()[0].id.to_string();
    assert_eq!(task_of(&world, &op).phase, Phase::Proposed, "and decides nothing: the offer stands");
    assert!(world.wires.begun().is_empty());
}

#[gpui_kit::test]
fn a_yes_that_does_not_hold_any_more_hands_nothing_over_and_says_so(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-stale");
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    let first = card(cx, &world).expect("a card");

    // The file that the task was to read is taken away between the look and the press.
    std::fs::remove_file(world.root.join("src/parser.rs")).expect("the file goes");
    press(cx, &world, DelegateAct::Approve { key: first.key.clone(), op: first.op.clone(), digest: first.digest.clone() });

    assert!(world.wires.begun().is_empty(), "nothing was handed over for a yes that was given to something else");
    let now = card(cx, &world).expect("the card stands again, from what is true now");
    assert!(now.notice.as_deref().is_some_and(|notice| notice.contains("changed")), "and it says why: {:?}", now.notice);
    assert_ne!(now.op, first.op, "it is another preview");
    assert!(now.pieces.iter().all(|piece| piece.label != "src/parser.rs") || now.left_out.iter().any(|(what, _)| what == "file src/parser.rs"), "the file is not among what goes: {now:?}");
    press(cx, &world, DelegateAct::Approve { key: now.key.clone(), op: now.op.clone(), digest: now.digest.clone() });
    assert_eq!(world.wires.begun().len(), 1, "a person who says yes to what stands now hands it over, once");
}

#[gpui_kit::test]
fn an_agent_that_cannot_do_the_work_is_no_card_and_no_start(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-unavailable");
    set_codex(cx, &world, crate::agents_health::Found::default());
    let refused = propose(cx, &world, proposal("Check the parser", &[]));
    assert!(refused.is_err(), "no card for work that no agent here can do: {refused:?}");
    assert!(card(cx, &world).is_none());
    assert!(world.wires.begun().is_empty(), "nothing was started");
    assert_eq!(tasks_kept(&world), 0, "and nothing is left over that a person would have to look at");
}

#[gpui_kit::test]
fn a_thread_that_is_no_assistants_hands_nothing_over(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-other");
    let refused = with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_propose(OTHER, proposal("Check the parser", &[]), window, cx));
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(tasks_kept(&world), 0, "no task was written down");
    assert!(world.wires.begun().is_empty());
}

#[gpui_kit::test]
fn a_rule_is_asked_of_apart_after_a_yes_and_serves_only_what_was_not_spoken(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-rule");
    open_mira(cx, &world);
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    yes(cx, &world);
    assert_eq!(world.wires.begun().len(), 1);

    // The yes that was just given asks, on a card of its own, whether it may be kept; it was not kept by being given.
    let keep = cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx)).keep.clone().expect("the question of a rule stands apart");
    assert!(world.stores.grants.read().rules().is_empty(), "no rule was made by the yes");
    let seen = drawn(cx, &world);
    assert!(seen.iter().any(|one| one == "chat-delegate-keep-yes") && seen.iter().any(|one| one == "chat-delegate-keep-no"), "{seen:?}");
    press(cx, &world, DelegateAct::Keep { grant: keep.grant.clone() });
    let rules = world.stores.grants.read().rules().to_vec();
    assert_eq!(rules.len(), 1, "one rule now");
    assert_eq!((rules[0].uses, rules[0].used), (5, 0), "for a few times, none used");

    // The next request of the same kind, written, is begun by the rule: no card, and the person sees the Thread of the work.
    let next = propose(cx, &world, proposal("Check the lexer", &[])).expect("the proposal is taken");
    assert!(matches!(next, Proposed::Begun { .. }), "a rule that a person made covers it: {next:?}");
    settle(cx, world.handle);
    assert_eq!(world.wires.begun().len(), 2, "begun, once");
    assert!(card(cx, &world).is_none(), "no card stands for work that a rule covers");

    // A spoken request is never begun by a rule: only a press on its card hands it over.
    let mut said = proposal("Check the tokens", &[]);
    said.spoken = true;
    let spoken = propose(cx, &world, said).expect("the proposal is taken");
    assert!(matches!(spoken, Proposed::Asked { .. }), "{spoken:?}");
    settle(cx, world.handle);
    assert_eq!(world.wires.begun().len(), 2, "nothing was begun for the spoken one");
    let offer = card(cx, &world).expect("its card stands");
    assert!(offer.spoken, "and says that only its press hands it over");
}

#[gpui_kit::test]
fn the_card_of_the_agents_stands_over_the_question_of_a_rule_and_neither_covers_the_other(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-tray");
    open_mira(cx, &world);
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    yes(cx, &world);
    assert!(cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx)).keep.is_some(), "the question of a rule stands");

    // The helper that the yes began takes its turn, as a begun helper does at once. The chip of the agents is for what works, asks, failed or is not yet told, and it goes while every helper
    // is idle (`AgentsFacts::is_settled`), so with a helper that never took its turn there is no chip to press; this fixture left that out from the day the chip began to go.
    hears(cx, &world, CHILD, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]);
    for _ in 0..2 {
        settle(cx, world.handle);
    }

    // The card of the agents opens with the helper that the yes began, over the row where the question of a rule already stands.
    super::super::popover_kit::open_chip(cx, world.handle, "chat-foot-chip-agents", "chat-family-card");
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    let seen = spots(cx, world.handle, "chat-");
    // The box of the tray itself is what is looked at: where the Thread is short it holds less than its card has (it scrolls), and what it holds is what a person sees.
    let (tray, question) = (seen.get("chat-foot-card").copied(), seen.get("chat-delegate-keep-strip").copied());
    let (Some([_, tray_top, _, tray_high]), Some([_, question_top, _, _])) = (tray, question) else {
        panic!("both stand: the card of the agents {tray:?} and the question {question:?}");
    };
    assert!(tray_top + tray_high <= question_top + 0.5, "the card of the agents ends at {} and the question begins at {question_top}: one is not over the other", tray_top + tray_high);
    assert!(seen.keys().any(|name| name.starts_with("chat-family-row-")), "the helper's row is in the card of the agents: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(seen.contains_key("chat-delegate-keep-yes") && seen.contains_key("chat-delegate-keep-no"), "and the answers to the question are there to be pressed");

    // The question is answered (not now). The press is outside the card of the agents, which shuts as it does for any press outside it; opened again, it has the place over the row to itself.
    click(cx, world.handle, "chat-delegate", "chat-delegate-keep-no");
    super::super::popover_kit::open_chip(cx, world.handle, "chat-foot-chip-agents", "chat-family-card");
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    let seen = spots(cx, world.handle, "chat-");
    assert!(!seen.contains_key("chat-delegate-keep-strip"), "the question is gone");
    let [_, top_now, _, high_now] = seen.get("chat-foot-card").copied().expect("the card of the agents is open");
    assert!(top_now + high_now > tray_top + tray_high + 1.0, "it comes down to the row where it was: {} against {}", top_now + high_now, tray_top + tray_high);
}

#[gpui_kit::test]
fn a_rule_that_is_listed_can_be_taken_back_and_then_covers_nothing(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-revoke");
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    yes(cx, &world);
    let keep = cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx)).keep.clone().expect("the question of a rule");
    press(cx, &world, DelegateAct::Keep { grant: keep.grant });
    let listed = cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx)).rules.clone();
    assert_eq!(listed.len(), 1, "the card of the agents lists the rule that stands");
    assert!(listed[0].name.contains("Mira") && listed[0].name.contains("Codex"), "{:?}", listed[0]);

    press(cx, &world, DelegateAct::Revoke { rule: listed[0].id.clone() });
    assert!(cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx)).rules.is_empty(), "taken back, it is not listed");
    let next = propose(cx, &world, proposal("Check the lexer", &[])).expect("the proposal is taken");
    assert!(matches!(next, Proposed::Asked { .. }), "with no rule a card waits for a person: {next:?}");
    assert_eq!(world.wires.begun().len(), 1, "only the first was begun");
}

#[gpui_kit::test]
fn the_door_makes_a_card_from_the_file_of_the_request_once_and_refuses_what_is_not_a_task(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-door");
    let request = |access: &str, title: &str| crate::assistant_hand::Request {
        title: title.to_string(),
        statement: "Say which inputs it cannot read.".to_string(),
        passages: vec![crate::assistant_hand::Passage { source: "the log".to_string(), text: "unexpected token".to_string() }],
        files: vec!["src/parser.rs".to_string()],
        access: access.to_string(),
        folder: None,
        press: None,
    };
    let key = crate::testkit::assistants::leave_offer(&request("read", "Check the parser")).expect("the request is left");
    let said = with(cx, world.handle, &world.ws, |ws, window, cx| ws.hand_asked(MINE, &key, false, window, cx));
    let Said::Offered(op) = said else { panic!("a card stands: {said:?}") };
    assert_eq!(task_of(&world, &op).phase, Phase::Proposed);
    let status = crate::assistant_hand::status_of(&world.stores.tasks, &op).expect("a status");
    assert_eq!((status.state, status.title.as_str()), ("asked", "Check the parser"), "what the assistant asks of the task is what the records say: asked, and not running");

    let again = with(cx, world.handle, &world.ws, |ws, window, cx| ws.hand_asked(MINE, &key, false, window, cx));
    assert!(matches!(again, Said::Refused(_)), "a request is read once: {again:?}");
    assert_eq!(tasks_kept(&world), 1);

    let key = crate::testkit::assistants::leave_offer(&request("delete", "Clean up")).expect("the request is left");
    let odd = with(cx, world.handle, &world.ws, |ws, window, cx| ws.hand_asked(MINE, &key, false, window, cx));
    assert!(matches!(&odd, Said::Refused(words) if words.contains("read or edit")), "a task may read or edit and nothing else: {odd:?}");

    let key = crate::testkit::assistants::leave_offer(&request("read", "From a Thread that is nobody's")).expect("the request is left");
    let nobody = with(cx, world.handle, &world.ws, |ws, window, cx| ws.hand_asked(OTHER, &key, false, window, cx));
    assert!(matches!(nobody, Said::Refused(_)), "{nobody:?}");
    assert_eq!(tasks_kept(&world), 1, "only the first made a task");
    assert!(world.wires.begun().is_empty(), "no door started anything");
}

/// A card that is pressed and a Thread that is at work and ends: the whole way, on stand-ins.
fn begin_by_press(cx: &mut TestAppContext, world: &World, title: &str) -> String {
    propose(cx, world, proposal(title, &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    yes(cx, world).op
}

#[gpui_kit::test]
fn the_thread_of_the_work_is_a_helper_of_the_thread_that_handed_it_over_and_its_end_is_told_there_once(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-end");
    let op = begin_by_press(cx, &world, "Check the parser");
    assert_eq!(link_of(&world, &op).thread, "child-1", "the Thread of the work is the one that opened behind");
    let live = cx.update(|cx| world.ws.read(cx).delegate.live.iter().map(|one| (one.pane, one.ended)).collect::<Vec<_>>());
    assert_eq!(live, vec![(CHILD, false)], "it is looked after, and it is not at its end");
    let tasks = cx.update(|cx| (world.ws.read(cx).is_a_task_thread(CHILD), world.ws.read(cx).is_a_task_thread(MINE)));
    assert_eq!(tasks, (true, false), "the Thread of the work is a task's, which no person began, and the Thread that handed it over is not");

    // It works, says what it found, and rests.
    hears(cx, &world, CHILD, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]);
    settle(cx, world.handle);
    settle(cx, world.handle);
    hears(cx, &world, CHILD, &[Event::Said { text: "Three inputs fail: the empty one, the long one and the odd one.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 2 }]);
    for _ in 0..4 {
        settle(cx, world.handle);
    }
    let told = world.wires.told();
    assert_eq!(told.len(), 1, "the end is told, once: {told:?}");
    assert_eq!(told[0].title, "Check the parser");
    assert_eq!(told[0].kind, ReportKind::Result, "the end of the work is told as a result: {told:?}");
    assert!(told[0].text.contains("Three inputs fail"), "in the Thread's own words: {}", told[0].text);
    assert_eq!(task_of(&world, &op).phase, Phase::Ended);

    // It rests again, and says the same: nothing more is told.
    hears(cx, &world, CHILD, &[Event::Started, Event::Done { how: How::Fine, words: String::new(), secs: 1 }]);
    for _ in 0..3 {
        settle(cx, world.handle);
    }
    assert_eq!(world.wires.told().len(), 1, "an end that is said again is not told again");
}

#[gpui_kit::test]
fn two_threads_that_end_out_of_order_are_told_each_for_its_own_task_and_a_duplicate_is_told_no_more(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-order");
    let first = begin_by_press(cx, &world, "First check");
    let second = begin_by_press(cx, &world, "Second check");
    assert_eq!((link_of(&world, &first).thread.as_str(), link_of(&world, &second).thread.as_str()), ("child-1", "child-2"));

    let end = |cx: &mut TestAppContext, op: &str, words: &str| {
        let events = vec![(link_of(&world, op), DelegateEvent::Ended { key: OperationId::try_from(op.to_string()).unwrap().report_key(0), how: Ending::Done, words: words.to_string() })];
        with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_report(events, window, cx));
        for _ in 0..3 {
            settle(cx, world.handle);
        }
    };
    end(cx, &second, "The second is done.");
    end(cx, &first, "The first is done.");
    end(cx, &second, "The second is done.");

    let told = world.wires.told();
    assert_eq!(told.iter().map(|one| one.title.as_str()).collect::<Vec<_>>(), ["Second check", "First check"], "each is told for its own task, in the order that they came: {told:?}");
    assert!(told[0].text.contains("The second is done.") && told[1].text.contains("The first is done."));
    assert_eq!((task_of(&world, &first).phase, task_of(&world, &second).phase), (Phase::Ended, Phase::Ended));
}

#[gpui_kit::test]
fn a_result_is_one_row_in_the_thread_that_handed_the_work_over_and_a_thread_that_is_not_open_is_told_nothing(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-row");
    let op = begin_by_press(cx, &world, "Check the parser");
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_ended_for_test(&op, "Three inputs fail.", window, cx));
    for _ in 0..4 {
        settle(cx, world.handle);
    }
    let task = task_of(&world, &op).id;
    let key = task.report_key(0);
    let before = items_of(cx, &world, MINE).len();
    let (_, caller) = cx.update(|cx| world.ws.read(cx).delegate_caller(MINE, cx)).expect("the original Thread");
    let job = |to: Caller, text: &str, key: &str| TellJob {
        to,
        task: task.clone(),
        title: "Check the parser".to_string(),
        key: key.to_string(),
        kind: ReportKind::Result,
        text: text.to_string(),
        cut: false,
        link: Link { host: String::new(), agent: "codex".to_string(), thread: "child-1".to_string() },
    };

    for wrong in [task.report_key(1), "report-1".to_string()] {
        let rejected = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&job(caller.clone(), "Three inputs fail.", &wrong), cx));
        assert!(matches!(rejected, Err(Failed::Nothing(_))));
    }
    let mut unrelated = job(caller.clone(), "Three inputs fail.", &key);
    unrelated.link.thread = "child-2".into();
    let rejected = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&unrelated, cx));
    assert!(matches!(rejected, Err(Failed::Nothing(_))));
    assert_eq!(items_of(cx, &world, MINE).len(), before);

    let mut stale = job(caller.clone(), "Three inputs fail.", &key);
    stale.cut = true;
    assert!(matches!(with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&stale, cx)), Err(Failed::Nothing(_))));
    let forged = job(caller.clone(), "An unrelated answer", &key);
    let rejected = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&forged, cx));
    assert!(matches!(rejected, Err(Failed::Nothing(_))));
    assert_eq!(items_of(cx, &world, MINE).len(), before);

    let receipt = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&job(caller.clone(), "Three inputs fail.", &key), cx));
    assert!(receipt.is_ok(), "{receipt:?}");
    let rows = items_of(cx, &world, MINE);
    assert_eq!(rows.len(), before + 1, "one row");
    assert!(matches!(rows.last(), Some(Item::Report { name, said, .. }) if name == "Check the parser" && said.contains("Three inputs fail")), "{:?}", rows.last());

    // The same notice again (a late or doubled event) is that row: the same receipt, and no second row.
    let again = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&job(caller.clone(), "Three inputs fail.", &key), cx));
    assert_eq!(again, receipt, "the same notice is answered as it was");
    assert_eq!(items_of(cx, &world, MINE).len(), before + 1, "and is not shown twice");

    let gone = Caller { thread: "a-conversation-that-is-not-open-here".to_string(), ..caller };
    let refused = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&job(gone, "Three inputs fail.", &key), cx));
    assert!(matches!(refused, Err(Failed::Nothing(_))), "told to a Thread that is not here, for certain nothing: {refused:?}");
    assert_eq!(items_of(cx, &world, MINE).len(), before + 1, "no row for it");
}

#[gpui_kit::test]
fn a_restart_ties_the_threads_that_are_open_to_the_one_that_handed_the_work_over_again_and_looks_after_them(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-restart");
    let op = begin_by_press(cx, &world, "Check the parser");
    assert_eq!(task_of(&world, &op).phase, Phase::Running);

    // Cursio starts again: the window knows nothing of what it looked after, the records do.
    cx.update(|cx| {
        world.ws.update(cx, |ws, _| {
            let (stores, doors, health) = (ws.delegate.stores.clone(), ws.delegate.doors.clone(), ws.delegate.health.clone());
            let mut fresh = Delegate::new(stores.people.clone());
            fresh.stores = stores;
            fresh.doors = doors;
            fresh.health = health;
            ws.delegate = fresh;
        })
    });
    assert!(cx.update(|cx| world.ws.read(cx).delegate.live.is_empty()), "nothing is looked after");
    let session = world.session();
    with(cx, world.handle, &world.ws, |ws, window, cx| {
        ws.delegate.told.clear();
        ws.delegate_thread_told(MINE, window, cx)
    });
    settle(cx, world.handle);
    let live = cx.update(|cx| world.ws.read(cx).delegate.live.iter().map(|one| (one.pane, one.ended)).collect::<Vec<_>>());
    assert_eq!(live, vec![(CHILD, false)], "the Thread that is open and at work is looked after again ({session})");
    assert_eq!(world.wires.begun().len(), 1, "and nothing was started by looking");

    // It ends after the restart: the end is told, once.
    hears(cx, &world, CHILD, &[Event::Started]);
    settle(cx, world.handle);
    settle(cx, world.handle);
    hears(cx, &world, CHILD, &[Event::Said { text: "All of it parses.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }]);
    for _ in 0..4 {
        settle(cx, world.handle);
    }
    assert_eq!(world.wires.told().len(), 1, "told once: {:?}", world.wires.told());
}

#[gpui_kit::test]
fn stop_on_the_row_of_one_thread_stops_that_task_only_and_what_the_thread_says_after_is_no_result(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-stop");
    let first = begin_by_press(cx, &world, "First check");
    let second = begin_by_press(cx, &world, "Second check");
    hears(cx, &world, CHILD, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]);

    // Stop on the row of the first, in the bar over Mira's field: the task is stopped through the records, and the Thread of the other is left as it was.
    let taken = with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_stop(MINE, CHILD, window, cx));
    assert!(taken, "the row of a task's Thread is stopped through the task");
    for _ in 0..4 {
        settle(cx, world.handle);
    }
    assert_eq!(world.wires.stopped(), vec!["child-1".to_string()], "the work of that Thread was stopped, and no other's");
    assert_eq!(task_of(&world, &first).phase, Phase::Interrupted, "the task says that it was stopped");
    assert_eq!(task_of(&world, &second).phase, Phase::Running, "the other task goes on");

    let stopped = task_of(&world, &first);
    let key = stopped.id.stop_key(stopped.stops);
    let count = |cx: &mut TestAppContext, pane| {
        items_of(cx, &world, pane).iter().filter(|item| matches!(item,
            Item::Report { task_key: Some(have), .. } if have == &key
        )).count()
    };
    assert_eq!(count(cx, MINE), 1);
    assert_eq!(count(cx, CHILD), 0);
    for _ in 0..2 {
        with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_restore_results(MINE, cx));
        assert_eq!(count(cx, MINE), 1);
    }

    // What the stopped Thread says as it comes to rest is no result of the task: nothing is told.
    hears(cx, &world, CHILD, &[Event::Done { how: How::Stopped, words: String::new(), secs: 1 }]);
    for _ in 0..4 {
        settle(cx, world.handle);
    }
    assert!(world.wires.told().is_empty(), "a stop is no end to tell: {:?}", world.wires.told());

    // A row that is no task's is left to the Stop that every helper has.
    let other = with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_stop(MINE, OTHER, window, cx));
    assert!(!other, "the Thread of no task is not taken");
    assert_eq!(world.wires.stopped().len(), 1, "and nothing more was stopped");
}

#[gpui_kit::test]
fn a_stop_that_the_window_is_asked_for_cancels_only_the_thread_that_the_task_began_and_only_once(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-stop-here");
    let op = begin_by_press(cx, &world, "Check the parser");
    let task = task_of(&world, &op);
    let id = task.id.clone();
    let key = id.stop_key(1);
    let ask = |cx: &mut TestAppContext, job: StopJob| with(cx, world.handle, &world.ws, move |ws, _, cx| ws.delegate_stop_here(&job, cx));
    let target = StopJob {
        id: id.clone(),
        key: key.clone(),
        host: task.host,
        account: task.account,
        agent: task.executor.agent,
        native: task.child.unwrap().native,
    };
    assert!(matches!(ask(cx, target.clone()), Err(Failed::Nothing(_))), "a predictable key alone cannot stop work");

    // Delay the window's reply so the real dispatcher leaves its claim in the ledger for delivery here.
    let delayed = Wires { delay_stop: true, ..Wires::default() };
    let run = cx.update(|cx| world.ws.read(cx).delegate.run.clone());
    assert!(with_handoffs(&world.stores, &run, &delayed, |handoffs| handoffs.stop(&id)).is_err());
    let waiting = task_of(&world, &op);
    assert_eq!(waiting.phase, Phase::Uncertain);
    assert_eq!(waiting.stopping.unwrap().key, key);
    assert_eq!(delayed.stopped(), vec![target.native.clone()]);
    let rejected = |cx: &mut TestAppContext, job| matches!(ask(cx, job), Err(Failed::Nothing(_)));
    assert!(rejected(cx, StopJob { host: "another-computer".into(), ..target.clone() }), "a remote Thread");
    assert!(rejected(cx, StopJob { account: "another-account".into(), ..target.clone() }), "another account");
    assert!(rejected(cx, StopJob { agent: "gemini".into(), ..target.clone() }), "another agent");
    assert!(rejected(cx, StopJob { native: "child-2".into(), ..target.clone() }), "another Thread");
    assert!(rejected(cx, StopJob { key: "stale".into(), ..target.clone() }), "a stale attempt");
    assert!(cx.update(|cx| world.ws.read(cx).delegate.stopped.is_empty()), "none of those was a stop");

    assert!(ask(cx, target.clone()).is_ok(), "the Thread that the task began is stopped");
    assert!(ask(cx, target.clone()).is_ok(), "the same stop again is that stop");
    assert!(rejected(cx, StopJob { native: "child-2".into(), ..target }), "a replay must match the original Thread");
    assert_eq!(cx.update(|cx| world.ws.read(cx).delegate.stopped.len()), 1, "it was made once");
}

mod queued_recovery;
