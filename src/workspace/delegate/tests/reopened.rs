//! The result of work that a helper with no Project handed to a second agent, as it stands once the window is opened again over the same files (`workspace/delegate.rs`, `delegate_restore_results`): the same
//! helper by the same id, the same conversation, and the result in that conversation once. `restored.rs` starts again on the SAME window (`start_again` swaps what the window knows of the work and keeps its
//! Thread and its panes); here the first window is let go of and a second one is made, with a new model of its own, which knows of the work only what the files of the helpers, the tasks and the yes's keep. A real
//! window of GPUI's test platform with stand-in panes; the agents that do the work are stand-ins (`Wires`), so that no agent is started, no account is read and nothing is sent anywhere.

use super::*;
use crate::assistant_memory::store::Memory;
use crate::assistant_space::Stand;
use crate::assistants::agent::Part;
use crate::assistants::id::{AssistantId, BindingId};
use crate::assistants::store::{Store, is_home};
use crate::open_door::Said;
use crate::projects::Recents;
use crate::wire::AgentState;
use crate::workspace::assistants::Act;
use crate::workspace::assistants_tests::{changed, found_agents};
use crate::workspace::profile_tab::NoProgramsOnPath;
use crate::workspace::tab_list_rows_tests::open;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FIRST: PaneId = 9892;
const KID: PaneId = 9893;
const AGAIN: PaneId = 9894;

/// The conversation that the agent of the helper names, the one that the stand-in that does the work names for its first start (`Wires::start`), and the words of the work and of its result.
const SESSION: &str = "ada-hand-session";
const HELPER: &str = "child-1";
const TITLE: &str = "Check the parser";
const WORDS: &str = "Three inputs fail: the empty one, the long one and the odd one.";

/// A window of Cursio over the files that `stores` keep, with no Project to list, Claude Code and Codex on the path, Codex signed in and nothing started. What it holds while it runs is put away in the order in
/// which a test puts away its own: the window's model first, the clock, the window and the program lookup after it.
struct Run {
    handle: AnyWindowHandle,
    ws: Entity<Workspace>,
    wires: Arc<Wires>,
    stores: Stores,
    _holds: Vec<Box<dyn std::any::Any>>,
}

/// The files of the helpers, of their tasks and of their yes's, as a window that is opened over them finds them: three paths and no more, so a second call is the same files read again.
fn stores_at(file: &Path, folder: &Path) -> Stores {
    Stores { people: store_at(file), tasks: Tasks::at(folder.join("tasks.json")), grants: Grants::at(folder.join("grants.json")) }
}

fn started(cx: &mut TestAppContext, tag: &str, tabs: &[(PaneId, &str)], stores: &Stores) -> Run {
    let no_path = NoProgramsOnPath::new();
    let link = crate::terminal::pretend_link_up();
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("handed-{tag}"));
    let (guard, handle, ws, clock) = open(cx, tabs, false);
    let wires = Arc::new(Wires::default());
    // What its person decided for the helpers is read from a file of the test's own, so that no page or card reads the person's.
    let decisions = crate::testkit::scratch::fresh(&format!("handed-memory-{tag}"));
    let memory = Memory::at(crate::assistant_memory::file::place_in(&decisions)).with_clock(|| 1_000);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.assistants.store = stores.people.clone();
            ws.assistants.notes.memory = memory;
            ws.delegate.stores = stores.clone();
            ws.delegate.doors = Some(wires.clone());
            ws.delegate.health = Some(health("codex", signed_in()));
        })
    });
    found_agents(cx, &ws, &["claude", "codex"]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[])));
    changed(cx, &ws);
    Run { handle, ws, wires, stores: stores.clone(), _holds: vec![Box::new(clock), Box::new(guard), Box::new(drafts), Box::new(link), Box::new(no_path)] }
}

/// Words typed in the name of the sheet that is open.
fn type_name(cx: &mut TestAppContext, run: &Run, name: &str) {
    let name = name.to_string();
    with(cx, run.handle, &run.ws, |ws, window, cx| {
        let field = ws.assistants.sheet.as_ref().expect("the sheet is open").name.clone();
        field.update(cx, |field, cx| field.type_text(&name, window, cx));
    });
    cx.run_until_parked();
}

/// The assistant of this name that is in use, and the folders that it is allowed in.
fn the_one_named(store: &Store, name: &str) -> (AssistantId, Vec<String>) {
    let kept = store.read();
    let mut found = kept.active().filter(|one| one.name == name);
    let one = found.next().expect("the assistant is kept");
    assert!(found.next().is_none(), "one assistant of the name {name}");
    (one.id.clone(), one.allowed.iter().map(|allowed| allowed.root.clone()).collect())
}

/// The tie of the helper `id` to the conversation `session`, as the file of the helpers keeps it.
fn binding_of(store: &Store, id: &AssistantId, session: &str) -> BindingId {
    let kept = store.read();
    let one = kept.get(id).expect("the helper is kept");
    one.bindings.iter().find(|binding| binding.is_active() && binding.conversation.as_deref() == Some(session)).map(|binding| binding.id.clone()).expect("tied to that conversation")
}

/// Ada is made by the sheet as a person makes her with no Project to choose: she talks with Claude Code and has Codex do her work, and her Thread opens in a folder of her own. Says her id, that folder and the
/// pane of her Thread.
fn made_by_the_sheet(cx: &mut TestAppContext, run: &Run) -> (AssistantId, String, PaneId) {
    with(cx, run.handle, &run.ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    type_name(cx, run, "Ada");
    with(cx, run.handle, &run.ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.agent = "claude".to_string();
        sheet.fields.works_agent = "codex".to_string();
    });
    with(cx, run.handle, &run.ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    assert!(run.ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()), "the sheet goes once Ada is made");
    let (id, roots) = the_one_named(&run.stores.people, "Ada");
    assert!(roots.len() == 1 && is_home(&roots[0]), "allowed in a folder of her own alone: {roots:?}");
    let pane = run.ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("her Thread is in front");
    (id, roots[0].clone(), pane)
}

/// What the agent of a Thread says of itself: its name, the folder it works in and the conversation that it holds.
fn hello(who: &str, folder: &str, session: &str) -> Event {
    Event::Hello { who: who.into(), cwd: folder.to_string(), ready: true, session: Some(session.to_string()) }
}

/// What the session of a Thread tells, with no time going by.
fn feed(cx: &mut TestAppContext, run: &Run, pane: PaneId, events: &[Event]) {
    let terminal = cx.update(|cx| run.ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(events, cx)));
}

/// What the session of a Thread tells, and a moment goes by for the window.
fn hear(cx: &mut TestAppContext, run: &Run, pane: PaneId, events: &[Event]) {
    feed(cx, run, pane, events);
    settle(cx, run.handle);
}

/// The folder that the Thread in `pane` works in, as the window that started it says it.
fn works_in(cx: &mut TestAppContext, run: &Run, pane: PaneId, folder: &str) {
    let terminal = cx.update(|cx| run.ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from(folder))));
}

/// Time goes by for the looks that the window makes at the Threads of its tasks and at the rows of a Thread that was told again.
fn looks(cx: &mut TestAppContext, run: &Run) {
    for _ in 0..6 {
        settle(cx, run.handle);
    }
}

/// One turn that the session tells: what the person said, and what the agent answered.
fn turn(number: u32) -> Vec<Event> {
    vec![
        Event::User { text: format!("question {number}"), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: format!("answer {number}"), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 1 },
    ]
}

fn items_in(cx: &mut TestAppContext, run: &Run, pane: PaneId) -> Vec<Item> {
    cx.update(|cx| run.ws.read(cx).panes[&pane].terminal.read(cx).chat().map(|log| log.items.clone()).unwrap_or_default())
}

/// The results that the Thread in `pane` shows: the name, the state and the words of each row.
fn results_in(cx: &mut TestAppContext, run: &Run, pane: PaneId) -> Vec<(String, AgentState, String)> {
    items_in(cx, run, pane)
        .into_iter()
        .filter_map(|item| match item {
            Item::Report { name, state, said, .. } => Some((name, state, said)),
            _ => None,
        })
        .collect()
}

fn task_in(stores: &Stores, op: &str) -> crate::assistant_tasks::record::Operation {
    let id = OperationId::try_from(op.to_string()).expect("the id of a task");
    stores.tasks.read().get(&id).cloned().expect("the task is kept")
}

#[gpui_kit::test]
fn a_helper_with_no_project_has_the_result_of_work_it_handed_out_once_in_the_same_conversation_in_a_window_opened_again(cx: &mut TestAppContext) {
    // The files of the journey: the helpers, and what the hand-overs keep. Both windows are started over them.
    let file = place("reopen-hand");
    let folder = crate::testkit::scratch::fresh("reopen-hand-tasks");

    let (id, home, binding, op, kept, row) = {
        let stores = stores_at(&file, &folder);
        let run = started(cx, "first", &[(FIRST, "one"), (KID, "kid")], &stores);

        // No Project: Ada is made by her sheet, her Thread opens in a folder of her own, and her agent names her conversation, which the window ties her to.
        let (id, home, pane) = made_by_the_sheet(cx, &run);
        assert!(pane != FIRST && pane != KID, "a Thread of her own");
        works_in(cx, &run, pane, &home);
        hear(cx, &run, pane, &[Event::Reset, hello("Claude Code", &home, SESSION)]);
        changed(cx, &run.ws);
        let binding = binding_of(&stores.people, &id, SESSION);

        // A second agent has a Thread of its own, where the stand-in doors will open the work.
        works_in(cx, &run, KID, &home);
        hear(cx, &run, KID, &[Event::Reset, hello("Codex", &home, HELPER)]);
        std::fs::create_dir_all(Path::new(&home).join("src")).expect("a folder");
        std::fs::write(Path::new(&home).join("src/parser.rs"), "fn parse() {}\n").expect("a file");

        // She asks to hand work over: the card stands over the field of her Thread, and nothing is begun until the person says yes.
        let proposed = with(cx, run.handle, &run.ws, |ws, window, cx| ws.delegate_propose(pane, proposal(TITLE, &[]), window, cx)).expect("the proposal is taken");
        let Proposed::Asked { op } = proposed else { panic!("a card waits for a person: {proposed:?}") };
        settle(cx, run.handle);
        assert!(run.wires.begun().is_empty(), "the proposal started nothing");
        let chat = cx.update(|cx| run.ws.read(cx).panes[&pane].chat.clone()).expect("her Thread shows a conversation");
        let offer = cx.update(|cx| chat.read(cx).delegate_shown(cx)).expect("the card stands over the field of her Thread");
        assert_eq!((offer.recipient.as_str(), offer.agent.as_str(), offer.op.as_str()), ("Ada", "Codex", op.as_str()), "who answers for the work, who does it, and which task the card is for");

        // The person says yes: the work begins once, in the second agent and in her folder, and the task is kept as running in the Thread that was made for it.
        cx.update(|cx| chat.update(cx, |_, cx| cx.emit(ChatEvent::Delegate(DelegateAct::Approve { key: offer.key.clone(), op: offer.op.clone(), digest: offer.digest.clone() }))));
        settle(cx, run.handle);
        settle(cx, run.handle);
        let begun = run.wires.begun();
        assert_eq!(begun.len(), 1, "one start: {begun:?}");
        let same = |a: &Path, b: &Path| a.canonicalize().unwrap_or(a.to_path_buf()) == b.canonicalize().unwrap_or(b.to_path_buf());
        assert!(begun[0].agent == "codex" && begun[0].access == Access::Read && begun[0].native == HELPER && same(&begun[0].folder, Path::new(&home)), "the agent, the right and the folder that the card named: {begun:?}");
        assert!(begun[0].first_message.contains("Run the parser on the odd inputs"), "the brief went to the second agent: {}", begun[0].first_message);
        let running = task_in(&stores, &op);
        assert_eq!(running.phase, Phase::Running, "the task runs in the Thread that was made");
        assert_eq!((&running.owner, running.caller.thread.as_str()), (&id, SESSION), "it is Ada's, handed out from her conversation");
        let tasks = cx.update(|cx| (run.ws.read(cx).is_a_task_thread(KID), run.ws.read(cx).is_a_task_thread(pane)));
        assert_eq!(tasks, (true, false), "the Thread of the work is the second agent's, and her Thread is not a task's");

        // The second agent does its work and ends its turn well, and the window looks at its Thread as it does while a task is at work: the result is kept, and her conversation is told through the doors, once.
        hear(cx, &run, KID, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]);
        settle(cx, run.handle);
        settle(cx, run.handle);
        hear(cx, &run, KID, &[Event::Said { text: WORDS.into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 2 }]);
        looks(cx, &run);
        let kept = task_in(&stores, &op);
        assert!(kept.phase == Phase::Ended && matches!(kept.delivery, Delivery::Delivered { .. }), "the result was told to her conversation: {:?} {:?}", kept.phase, kept.delivery);
        let words = kept.report.as_ref().map(|report| report.text.clone()).expect("the records keep the result");
        assert!(words.contains("Three inputs fail"), "in the second agent's own words: {words}");
        let told = run.wires.told();
        assert!(told.len() == 1 && told[0].title == TITLE && matches!(told[0].kind, ReportKind::Result), "told once, as the result of that task: {told:?}");

        // Ada receives it: the doors of the window put it in her Thread as one row, and in no other.
        with(cx, run.handle, &run.ws, |ws, _, cx| ws.delegate_row_for_test(&op, cx)).expect("her Thread is open");
        settle(cx, run.handle);
        let row = vec![(TITLE.to_string(), AgentState::Done, words)];
        assert_eq!(results_in(cx, &run, pane), row, "her Thread shows the result as one row");
        assert!(results_in(cx, &run, KID).is_empty(), "and the Thread of the work shows none");
        (id, home, binding, op, kept, row)
    };

    // Cursio is closed and opened again: a new window and a new model of it over the same files, which knows of the work only what the records keep, and doors of their own that have been told nothing.
    let stores = stores_at(&file, &folder);
    let run = started(cx, "again", &[(AGAIN, "one")], &stores);
    assert_eq!(the_one_named(&stores.people, "Ada"), (id.clone(), vec![home.clone()]), "the same helper, by the same id, in the same folder of her own");
    assert_eq!(binding_of(&stores.people, &id, SESSION), binding, "tied to the same conversation, by the same tie");
    let again = task_in(&stores, &op);
    assert_eq!(again.phase, kept.phase, "the task is as it was");
    assert_eq!(again.delivery, kept.delivery, "and so is what the records say of its delivery");
    assert_eq!(again.report.as_ref().map(|report| report.text.as_str()), kept.report.as_ref().map(|report| report.text.as_str()), "and its result");
    assert_eq!((&again.owner, again.caller.thread.as_str()), (&id, SESSION), "it is still Ada's, from her conversation");

    // A press on her goes back to her conversation, and her Thread opens in the new window.
    let act = run.ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
    let Act::Resume { past, .. } = act else { panic!("a press on her goes back to her conversation") };
    assert_eq!(past.id, SESSION, "the conversation that she was tied to, and no new one");
    let said = with(cx, run.handle, &run.ws, |ws, window, cx| ws.talk_to_assistant(id.as_str(), window, cx));
    assert!(matches!(said, Said::Opened), "her Thread opens");
    let pane = run.ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("her Thread is in front");
    assert_ne!(pane, AGAIN, "a Thread of her own");

    // Its agent tells the conversation again from its beginning, and nothing that the old window made for it is in that: no result stands until the rows have stood still.
    let mut told = vec![Event::Reset, hello("Claude Code", &home, SESSION)];
    told.extend(turn(0));
    feed(cx, &run, pane, &told);
    assert!(results_in(cx, &run, pane).is_empty(), "the session has no row of the work, and no look was made at its rows yet");
    looks(cx, &run);
    assert_eq!(results_in(cx, &run, pane), row, "the result is back in her conversation, once, from what the records kept");
    let items = items_in(cx, &run, pane);
    assert!(matches!(items.last(), Some(Item::Report { .. })), "at the end of her Thread");

    // The records were only read: no start, no notice through the new doors, no second task, no second tie, and a notice that comes late with the key of that result is the row that was put back.
    assert!(run.wires.begun().is_empty() && run.wires.told().is_empty(), "nothing was begun or told through the new doors: {:?} {:?}", run.wires.begun(), run.wires.told());
    assert_eq!(stores.tasks.read().all().len(), 1, "no second task was made");
    assert_eq!(task_in(&stores, &op).delivery, kept.delivery, "what the records say of the delivery is what it was");
    // The second agent's Thread is tied to her as the one that does her work (`Part::Works`); the conversation that she talks in is one.
    let ties = stores.people.read().get(&id).map(|one| one.bindings.iter().filter(|tie| tie.is_active() && tie.part == Part::Talks).count());
    assert_eq!(ties, Some(1), "and no other conversation was tied to her to talk in");
    with(cx, run.handle, &run.ws, |ws, _, cx| ws.delegate_row_for_test(&op, cx)).expect("the same notice is the same row");
    assert_eq!(results_in(cx, &run, pane).len(), 1, "a notice that comes late adds no row");

    // Her page lists the task once, as done, in the window that was opened again.
    let space = run.ws.read_with(cx, |ws, cx| ws.space_of(pane, true, cx)).and_then(|given| given.space).expect("her Thread has a page");
    assert_eq!((space.name.as_str(), space.assistant.as_str()), ("Ada", id.as_str()), "it is her page");
    let lines: Vec<_> = space.tasks.iter().filter(|line| line.key == op).collect();
    assert!(lines.len() == 1 && lines[0].stand == Stand::Done, "her page lists the task once, and as done");
    assert_eq!(space.tasks.len(), 1, "and no other");
}
