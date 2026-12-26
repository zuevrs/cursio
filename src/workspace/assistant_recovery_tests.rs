//! A saved assistant whose first Thread cannot open: `Create & open` makes the assistant in ONE write and then opens its Thread, so a Thread that cannot open (the agent is gone, signed out, or fails
//! at its start) must leave what was typed saved as it was typed, findable and openable again, with nothing sent and nothing lost from the Thread it was made from.
//!
//! A real window of GPUI's test platform with stand-in panes and the assistants in a file of the test's own: no agent is started (`NoProgramsOnPath`), an agent that is "gone" is one that the window
//! does not find, and an agent that "fails at its start" is a pane that is told what such a program tells (`Event::Note`, `Event::Over`). Nothing here is a real agent, account or device.

use super::agent_door_tests::settings_asked;
use super::assistants::Act;
use super::assistants_tests::{changed, counts, found_agents, project_folder, scene, tie, with};
use super::popover_kit::{arrived, click};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistants::agent::{Next, Part};
use crate::assistants::binding::Identity;
use crate::assistants::opening;
use crate::assistants::record::{Draft, Scope, Seat};
use crate::open_door::Said;
use crate::projects::Recents;
use crate::testkit::assistants::{of_project, personal};
use gpui_kit::{AnyWindowHandle, Keystroke, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const BASE: PaneId = 9801;
const SOURCE: PaneId = 9802;

fn seat_with(agent: &str, model: &str) -> Seat {
    Seat { agent: agent.to_string(), model: Some(model.to_string()) }
}

/// What the pane says in its corner, where it says anything.
fn note_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| ws.read(cx).panes[&pane].note.as_ref().map(|note| note.text.clone()))
}

/// The pane that has the keyboard in the tab in front.
fn front(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> PaneId {
    ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("a tab is in front")
}

/// What a program of an agent tells its pane: the Thread shows what it said.
fn hear(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, events: &[crate::chat::Event]) {
    let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(events, cx)));
    cx.run_until_parked();
}

/// A Thread of Claude Code in `cwd` that has begun its session, in a tab of its own that is in front: the Thread that an assistant is made from.
fn source_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, cwd: &std::path::Path) {
    let events = [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: cwd.to_string_lossy().into_owned(), ready: true, session: Some("recovery-source".to_string()) },
    ];
    with(cx, handle, ws, |ws, window, cx| {
        ws.thread_for_test(SOURCE, &events, window, cx);
        let last = ws.tabs.len() - 1;
        ws.select_tab_at(last, window, cx);
    });
    let terminal = cx.update(|cx| ws.read(cx).panes[&SOURCE].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(cwd.to_path_buf())));
}

fn type_name(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, name: &str) {
    let name = name.to_string();
    with(cx, handle, ws, |ws, window, cx| {
        let field = ws.assistants.sheet.as_ref().expect("the sheet is open").name.clone();
        field.update(cx, |field, cx| field.type_text(&name, window, cx));
    });
    cx.run_until_parked();
}

/// Words typed where the keyboard is in the sheet (what the `type` step of a script does).
fn type_in_sheet(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, text: &str) {
    let text = text.to_string();
    let heard = with(cx, handle, ws, |ws, window, cx| ws.assistant_sheet_type(&text, window, cx));
    assert!(heard, "the keyboard is in a field of the sheet");
    cx.run_until_parked();
}

fn press_key(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &'static str) {
    handle.update(cx, |_, window, cx| window.dispatch_keystroke(Keystroke::parse(key).expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
}

/// A press on the assistant: what the window does for it.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, id: &crate::assistants::id::AssistantId) -> Said {
    with(cx, handle, ws, |ws, window, cx| ws.talk_to_assistant(id.as_str(), window, cx))
}

#[gpui_kit::test]
fn an_assistant_whose_agent_cannot_start_is_kept_as_typed_and_opens_when_the_agent_is_back(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "recover-unavailable", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    // The agent lists two models, as a Thread of it said (the sheet asks no agent for them).
    crate::small_jobs::seen("claude", vec![("opus".to_string(), "Opus 4.5".to_string()), ("sonnet".to_string(), "Sonnet 4.5".to_string())]);
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("recover-unavailable");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&root))));
    // The Thread that the assistant is made from has words half written in it.
    source_thread(cx, handle, &ws, &root);
    let chat = ws.read_with(cx, |ws, _| ws.panes[&SOURCE].chat.clone()).expect("the pane is a Thread");
    with(cx, handle, &ws, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx)));
    let (settings, _ears) = settings_asked(cx, &ws);
    let before = counts(cx, &ws);

    // Typed and chosen: the name, the role, a model picked for what it talks with and an id that no list has for what does its work.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    arrived(cx, handle, "assistant-sheet");
    type_name(cx, handle, &ws, "Mira");
    // A personal draft starts without a grant even inside the source Thread.
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().unwrap().fields.folders.is_empty()));
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-0");
    with(cx, handle, &ws, |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.role = "keeps my reviews short".to_string());
    click(cx, handle, "assistant-sheet", "assistant-sheet-more");
    click(cx, handle, "assistant-sheet", "assistant-sheet-model");
    click(cx, handle, "assistant-sheet", "assistant-sheet-model-row-1");
    // MENDED TO THE NEW FACT: the model that does its work is typed once a person has said that another agent or model does it.
    click(cx, handle, "assistant-sheet", "assistant-sheet-executor");
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-model");
    type_in_sheet(cx, handle, &ws, "my-gateway/x-1");
    press_key(cx, handle, "enter");
    let held = ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| (sheet.fields.model.clone(), sheet.fields.works_model.clone())));
    assert_eq!(held, Some(("opus".to_string(), "my-gateway/x-1".to_string())), "the models are what was picked and what was typed");

    // The agent is gone when Create & open is pressed.
    found_agents(cx, &ws, &[]);
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");

    let kept = store.read();
    let mira = kept.active().find(|one| one.name == "Mira").expect("Mira is made, though its Thread could not open");
    let id = mira.id.clone();
    assert_eq!(mira.role, "keeps my reviews short", "with the role that was typed");
    assert_eq!(mira.talks, seat_with("claude", "opus"), "the agent and the model it talks with, as chosen");
    assert_eq!(mira.works, Some(seat_with("claude", "my-gateway/x-1")), "and the model that does its work, an id that no list has, as it was typed");
    assert!(matches!(mira.scope, Scope::Personal), "of the scope that was chosen");
    assert_eq!(mira.allowed.iter().map(|allowed| allowed.root.clone()).collect::<Vec<_>>(), [root.to_string_lossy().to_string()], "allowed in the Project that was shown and in no other");
    assert!(mira.bindings.is_empty(), "no conversation is tied before an agent has named one");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()), "what the sheet held is saved, so the sheet is gone");
    assert_eq!(counts(cx, &ws), before, "nothing opened: no tab and no pane were made for it");
    assert_eq!(*settings.borrow(), ["claude"], "the page of the agent in Settings was asked for: the one thing to do about it");
    let said = note_of(cx, &ws, SOURCE).expect("the Thread in front says why nothing opened");
    assert!(said.starts_with("Mira"), "and whose Thread it is: {said}");
    assert_eq!(chat.read_with(cx, |chat, cx| chat.draft(cx)), "half a thought", "what was half written in the Thread it was made from is still there");

    // It is found again: in the list of the assistants, with the one thing to do about its agent.
    let lines = ws.read_with(cx, |ws, cx| ws.assistant_lines(cx));
    let line = lines.iter().find(|line| line.name == "Mira").expect("it is in the list, where it is found again");
    assert_eq!(line.repair.as_ref().map(|blocked| blocked.next), Some(Next::Install), "with the way to mend its agent");

    // The agent is back. Making it again with the same name is refused, and the sheet keeps what was typed: there is no second assistant, and no Thread opens for it.
    found_agents(cx, &ws, &["claude"]);
    changed(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    arrived(cx, handle, "assistant-sheet");
    type_name(cx, handle, &ws, "Mira");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let (fault, name, agent) = ws.read_with(cx, |ws, _| {
        let sheet = ws.assistants.sheet.as_ref().expect("a refused save leaves the sheet");
        (sheet.fault.clone(), sheet.fields.name.clone(), sheet.fields.agent.clone())
    });
    assert!(fault.is_some() && name == "Mira" && agent == "claude", "the refusal is said in words and what was typed stays: {fault:?} {name} {agent}");
    assert_eq!(store.read().active().filter(|one| one.name == "Mira").count(), 1, "so the second try made no second assistant");
    assert_eq!(counts(cx, &ws), before, "and opened nothing");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));

    // Pressing the assistant is the retry: it begins its Thread with the model that was chosen for it, and nothing is sent with it.
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
    let Act::Begin { line, talks, .. } = act else { panic!("with its agent back, a press on it begins its Thread") };
    assert_eq!(talks, seat_with("claude", "opus"), "with the agent and the model that were saved");
    assert!(line.contains("opus"), "the model reaches the agent's start: {line}");
    assert!(!line.contains("half a thought") && !line.contains("keeps my reviews short"), "no word of the Thread it was made from, or of its role, goes with it: {line}");
    assert!(matches!(press(cx, handle, &ws, &id), Said::Opened), "the press opens its Thread");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "one Thread, one tab");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(id.clone()), "and it is Mira's own");
    assert_eq!(chat.read_with(cx, |chat, cx| chat.draft(cx)), "half a thought", "the words half written in the first Thread are still where they were");
    assert_eq!(store.read().get(&id).map(|one| one.works.clone()), Some(Some(seat_with("claude", "my-gateway/x-1"))), "and the model for its work was kept through the retry");
}

#[gpui_kit::test]
fn pressing_create_twice_and_leaving_the_sheet_make_one_assistant_and_one_thread_and_none(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "recover-twice", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("recover-twice");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&root))));
    let before = counts(cx, &ws);

    // A sheet that is left makes nothing, and opens nothing.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    type_name(cx, handle, &ws, "Wren");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));
    assert_eq!(store.read().active().count(), 0, "nothing was made");
    assert_eq!(counts(cx, &ws), before, "nothing was opened");

    // Create & open pressed twice: the first makes the assistant and opens its Thread, the second finds no sheet.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    type_name(cx, handle, &ws, "Wren");
    with(cx, handle, &ws, |ws, window, cx| {
        ws.save_assistant_sheet(window, cx);
        ws.save_assistant_sheet(window, cx);
    });
    assert_eq!(store.read().active().filter(|one| one.name == "Wren").count(), 1, "one assistant");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and one Thread, in one tab");
}

#[gpui_kit::test]
fn a_thread_that_fails_to_start_is_where_a_press_goes_and_another_begins_only_when_it_is_closed(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "recover-startup", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("recover-startup");
    let root_text = root.to_string_lossy().to_string();
    let draft = Draft { talks: seat_with("claude", "opus"), works: Some(seat_with("claude", "sonnet")), ..of_project("Mira", &root_text) };
    let id = store.create(draft).expect("made");
    changed(cx, &ws);
    let before = counts(cx, &ws);

    // The first press begins its Thread. Its agent fails at the start: the Thread says so, and its program is over.
    assert!(matches!(press(cx, handle, &ws, &id), Said::Opened));
    let first = front(cx, &ws);
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "its Thread is open");
    hear(cx, &ws, first, &[crate::chat::Event::Reset, crate::chat::Event::Note { text: "The agent could not start".into(), bad: true }, crate::chat::Event::Over]);

    // Pressing again goes back and forth between the Thread that failed and where the person was: no second Thread is begun, whatever the number of presses.
    for _ in 0..4 {
        let act = ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
        assert!(!matches!(act, Act::Begin { .. }), "a press does not begin another Thread while the first is open");
        press(cx, handle, &ws, &id);
        assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and no pane or tab is added");
    }

    // The Thread that failed is closed: the next press begins its Thread again, with the same agent and model.
    let index = ws.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.root.leaves().contains(&first))).expect("the Thread has its tab");
    with(cx, handle, &ws, |ws, window, cx| ws.close_tab_for_good(index, window, cx));
    assert_eq!(counts(cx, &ws), before, "the tab went");
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
    let Act::Begin { talks, .. } = act else { panic!("with the Thread gone, a press begins it again") };
    assert_eq!(talks, seat_with("claude", "opus"), "with what was saved");
    assert!(matches!(press(cx, handle, &ws, &id), Said::Opened));
    let second = front(cx, &ws);
    assert_ne!(first, second, "a new Thread");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and one at a time");

    // Its agent names the conversation: the assistant is tied to it, once, and to nothing else.
    hear(
        cx,
        &ws,
        second,
        &[crate::chat::Event::Reset, crate::chat::Event::Hello { who: "Claude Code".into(), cwd: root_text.clone(), ready: true, session: Some("conv-recovered".to_string()) }],
    );
    let kept = store.read();
    let mira = kept.get(&id).expect("kept");
    let tied: Vec<_> = mira.bindings.iter().filter(|binding| binding.is_active() && binding.part == Part::Talks).collect();
    assert_eq!(tied.len(), 1, "one tie of what it talks with: {:?}", mira.bindings);
    assert_eq!(tied[0].conversation.as_deref(), Some("conv-recovered"), "to the conversation that its agent named");
    assert_eq!(mira.works, Some(seat_with("claude", "sonnet")), "and the saved agent for its work is as it was");
}

// Pins what the pending-Thread guard of `assistants.rs` mends: a Thread begun for an assistant, which has not named its conversation yet, went on being "the Thread of the assistant" after the assistant was
// changed to another agent, and for a press made from another Project of the same assistant; the press went to the wrong Thread (an old agent, or another Project's folder) instead of beginning its own.
#[gpui_kit::test]
fn a_thread_begun_before_the_agent_was_changed_is_no_longer_the_one_a_press_goes_to(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "recover-changed", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude", "codex"]);
    let root = project_folder("recover-changed");
    let id = store.create(of_project("Mira", &root.to_string_lossy())).expect("made");
    changed(cx, &ws);
    assert!(matches!(press(cx, handle, &ws, &id), Said::Opened));
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(id.clone()), "the Thread that was begun is hers until she is changed");

    // The agent it talks with is changed to another, in the sheet that changes it.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
    with(cx, handle, &ws, |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.agent = "codex".to_string());
    with(cx, handle, &ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()), "the change is saved");
    changed(cx, &ws);
    assert_eq!(store.read().get(&id).map(|one| one.talks.agent.clone()).as_deref(), Some("codex"));
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), None, "the Thread of the old agent is a Thread like any other: it is not hers any more");
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
    let Act::Begin { talks, .. } = act else { panic!("a press begins a Thread with the agent that she talks with now") };
    assert_eq!(talks.agent, "codex", "and not the Thread of the agent that she had");
}

#[gpui_kit::test]
fn a_press_from_another_project_begins_there_and_does_not_go_to_the_thread_begun_in_the_first(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "recover-projects", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (one, other) = (project_folder("recover-projects-a"), project_folder("recover-projects-b"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[one.clone(), other.clone()])));
    let (in_one, in_other) = (of_project("Wren", &one.to_string_lossy()).allowed, of_project("Wren", &other.to_string_lossy()).allowed);
    let draft = Draft { allowed: [in_one, in_other].concat(), ..personal("Wren") };
    let id = store.create(draft).expect("made");
    changed(cx, &ws);
    // Recents alone cannot authorize an arbitrary first Thread. Start in the current Project.
    let terminal = cx.update(|cx| ws.read(cx).panes[&BASE].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(one.clone())));
    let (first, second) = (&one, &other);
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
    let Act::Begin { cleared, .. } = act else { panic!("the first press begins her Thread") };
    assert!(&cleared.folder == first, "in one of her Projects: {:?}", cleared.folder);
    assert!(matches!(press(cx, handle, &ws, &id), Said::Opened));
    let panes = counts(cx, &ws);

    // The person is now in her other Project and presses her again: her Thread there begins, and the Thread of the first Project is not the one that comes to the front.
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(second.clone())));
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
    let Act::Begin { cleared, .. } = act else { panic!("from the other Project a press begins her Thread there, and does not bring the first one to the front") };
    assert!(&cleared.folder == second, "in the Project that the person is in: {:?}", cleared.folder);
    assert!(matches!(press(cx, handle, &ws, &id), Said::Opened));
    assert_eq!(counts(cx, &ws), (panes.0 + 1, panes.1 + 1), "one more Thread, for the other Project");
}

#[gpui_kit::test]
fn after_an_account_change_the_assistant_begins_anew_and_its_namesake_in_another_folder_is_not_touched(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "recover-account", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (here, there) = (project_folder("recover-account-a"), project_folder("recover-account-b"));
    let (here_id, there_id) = (
        store.create(of_project("Mira", &here.to_string_lossy())).expect("made"),
        store.create(of_project("Mira", &there.to_string_lossy())).expect("the same name in another folder is another assistant"),
    );
    assert_ne!(here_id, there_id, "two assistants of one name are two identities");
    // The first was begun while the agent was signed in as `work`; the other as the account that the window runs as.
    let work = Identity { host: String::new(), agent: "claude".to_string(), account: "work".to_string() };
    let cleared = store.read().get(&here_id).cloned().expect("kept").check_use("", &here).expect("allowed");
    opening::remember(&store, &here_id, &cleared, &work, "conv-work").expect("tied");
    tie(&store, &there_id, &there, "claude", "conv-there");
    changed(cx, &ws);
    let kind = |cx: &mut TestAppContext, id: &crate::assistants::id::AssistantId| match ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx)) {
        Act::Resume { .. } => "resume",
        Act::Begin { .. } => "begin",
        Act::Front(_) => "front",
        Act::Back => "back",
        _ => "other",
    };
    assert_eq!((kind(cx, &here_id), kind(cx, &there_id)), ("other", "resume"), "a named account needs its own identity before resume");
    let there_before = store.read().get(&there_id).cloned().expect("kept");

    // The account `work` is gone: what was tied on it ends, for that assistant only.
    assert_eq!(store.end_account("", "claude", "work").expect("written"), 1, "one tie ended");
    changed(cx, &ws);
    assert_eq!(kind(cx, &here_id), "begin", "the assistant that was tied on the gone account begins a new conversation, and does not go back to the old one");
    assert_eq!(kind(cx, &there_id), "resume", "its namesake in the other folder still goes back to its own");
    assert_eq!(store.read().get(&there_id).cloned().as_ref(), Some(&there_before), "and its record is as it was, byte for byte: not its name, its Project, its tie or its revision");

    // The new conversation is tied to the assistant that was pressed, and to no other of the name.
    assert!(matches!(press(cx, handle, &ws, &here_id), Said::Opened));
    let thread = front(cx, &ws);
    hear(cx, &ws, thread, &[crate::chat::Event::Reset, crate::chat::Event::Hello { who: "Claude Code".into(), cwd: here.to_string_lossy().into_owned(), ready: true, session: Some("conv-new".to_string()) }]);
    let kept = store.read();
    let tied: Vec<_> = kept.get(&here_id).expect("kept").bindings.iter().filter(|binding| binding.is_active() && binding.part == Part::Talks).collect();
    assert_eq!(tied.len(), 1, "one tie, the new one");
    assert_eq!(tied[0].conversation.as_deref(), Some("conv-new"));
    assert_eq!(tied[0].who.account, "", "as the account that the window runs as");
    assert_eq!(kept.get(&there_id), Some(&there_before), "the namesake was not touched by any of it");
}

#[gpui_kit::test]
fn a_saved_child_wins_over_a_stopped_worker_after_switching_assistants(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "recover-child", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("recover-child");
    let root_text = root.to_string_lossy().to_string();
    let draft = Draft { talks: seat_with("claude", "opus"), works: Some(seat_with("claude", "sonnet")), ..of_project("Mira", &root_text) };
    let id = store.create(draft).expect("made");
    changed(cx, &ws);
    let before = counts(cx, &ws);

    // The first press begins its Thread. Its agent fails at the start: the Thread says so, and its program is over.
    assert!(matches!(press(cx, handle, &ws, &id), Said::Opened));
    let first = front(cx, &ws);
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "its Thread is open");
    hear(cx, &ws, first, &[crate::chat::Event::Reset, crate::chat::Event::Note { text: "The agent could not start".into(), bad: true }, crate::chat::Event::Over]);

    with(cx, handle, &ws, |ws, window, cx| {
        ws.space_conversation(first, &id, cx);
        let chat = ws.panes[&first].chat.clone().expect("composer");
        chat.update(cx, |chat, cx| chat.type_text("unsent-child", window, cx));
    });
    let other = store.create(of_project("Ada", &root_text)).expect("another owner");
    tie(&store, &id, &root, "claude", "saved-child");
    changed(cx, &ws);
    assert!(matches!(ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx)), Act::Resume { .. }));
    assert!(matches!(press(cx, handle, &ws, &other), Said::Opened));
    let second = front(cx, &ws);
    assert_ne!(first, second);
    let held = counts(cx, &ws);
    for _ in 0..3 {
        ws.read_with(cx, |ws, cx| {
            let draft = |pane| ws.panes[&pane].chat.as_ref().expect("composer").read(cx).draft(cx);
            assert_eq!(draft(first), "unsent-child");
            assert!(draft(second).is_empty());
            let Act::Resume { past, .. } = ws.assistant_act(id.as_str(), cx) else { panic!("expected the saved child") };
            assert_eq!(past.id, "saved-child");
            assert!(matches!(ws.assistant_act(other.as_str(), cx), Act::Back));
        });
        assert_eq!(front(cx, &ws), second);
        assert_eq!(counts(cx, &ws), held);
    }
}
