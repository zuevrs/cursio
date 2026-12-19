//! A new assistant that is made from an example, as the window carries it from the press that asks for the sheet to the file that a handle with no memory of the window reads afterwards: `Make another
//! like it…` on the menu of the row of an assistant, and `Make an assistant…` on the card of a range of picked messages (the Thread's side of that press is `chat_ui/window_tests/range_copy.rs`). The
//! tests follow one person's path: what the sheet begins with, that an edit that is cancelled leaves nothing on the disk and nothing in the next sheet, that a refusal keeps what was typed and the
//! retry makes ONE assistant, and that of the example only its role and agents reach the copy (never its Projects, its private folder, its conversations, its names or a key that this build does not
//! know) while the example is the bytes it was. What the memory, the rules, the tasks and the background work of an assistant are kept under is its id, and a copy has an id of its own.
//!
//! A real window of GPUI's test platform with stand-in panes and files of the test's own: no agent is started, no model is asked and nothing is sent.

use super::assistant_sheet::Began;
use super::assistants::Act;
use super::assistants_tests::{changed, counts, found_agents, project_folder, tie, with};
use super::popover_kit::{arrived, click};
use super::profile_tab::NoProgramsOnPath;
use super::tab_list_rows_tests::{Opened, open};
use super::*;
use crate::assistants::file;
use crate::assistants::id::AssistantId;
use crate::assistants::record::{Draft, Scope, Seat};
use crate::assistants::sheet::Fields;
use crate::assistants::store::{Store, is_home};
use crate::projects::Recents;
use crate::testkit::assistants::{of_project, personal, place, store_at};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::{Path, PathBuf};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const BASE: PaneId = 9745;
const SOURCE: PaneId = 9746;

fn seat_with(agent: &str, model: &str) -> Seat {
    Seat { agent: agent.to_string(), model: Some(model.to_string()) }
}

/// A window with one tab and the assistants kept in a file of this test's own (none in it), and where the file is, so that a second handle can be put on it.
fn scene_at(cx: &mut TestAppContext, tag: &str) -> (Opened, Store, PathBuf) {
    let opened = open(cx, &[(BASE, "one")], false);
    let file = place(tag);
    let store = store_at(&file);
    cx.update(|cx| opened.2.update(cx, |ws, _| ws.assistants.store = store.clone()));
    (opened, store, file)
}

/// What the open sheet holds: its fields and where its words came from.
fn held(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(Fields, Option<Began>)> {
    ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| (sheet.fields.clone(), sheet.began.clone())))
}

/// The sheet's refusal, in words, and what it holds.
fn refused(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Option<String>, Fields) {
    ws.read_with(cx, |ws, _| {
        let sheet = ws.assistants.sheet.as_ref().expect("a refused save leaves the sheet");
        (sheet.fault.clone(), sheet.fields.clone())
    })
}

/// A Thread of Claude Code in `cwd` that has begun its session, in a tab of its own that is in front: where the person stands when they ask for the sheet.
fn thread_in(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId, cwd: &Path) {
    let events = [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: cwd.to_string_lossy().into_owned(), ready: true, session: Some(format!("copy-scope-{pane}")) },
    ];
    with(cx, handle, ws, |ws, window, cx| {
        ws.thread_for_test(pane, &[], window, cx);
        let last = ws.tabs.len() - 1;
        ws.select_tab_at(last, window, cx);
    });
    // The folder of the pane is told before its agent speaks, as a pane that was begun in a folder has it; the window makes the Thread's view once the agent has said who it is.
    let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(cwd.to_path_buf());
            terminal.hears(&events, cx);
        })
    });
    cx.run_until_parked();
}

/// The person is in `folder`: the pane in front says that is where it works, as the pane of a program that was begun there does. Nothing is opened.
fn stand_in(cx: &mut TestAppContext, ws: &Entity<Workspace>, folder: &Path) {
    let front = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("a tab is in front");
    let terminal = cx.update(|cx| ws.read(cx).panes[&front].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.to_path_buf())));
}

/// A press on `Make another like it…` in the menu of the row of `id`, as a person makes it.
fn press_like(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, store: &Store, id: &AssistantId) {
    let revision = store.read().get(id).map(|one| one.revision).expect("the assistant is kept");
    with(cx, handle, ws, |ws, window, cx| ws.open_assistant_menu(id.clone(), revision, gpui_kit::point(gpui_kit::px(60.0), gpui_kit::px(160.0)), window, cx));
    arrived(cx, handle, "assistant-menu");
    click(cx, handle, "assistant-menu", "assistant-menu-like");
    arrived(cx, handle, "assistant-sheet");
}

/// The card of a range in the Thread of `pane` tells the window what a press on `Make an assistant…` tells it: the words proposed for the role and how many messages they were made from.
fn press_from_messages(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId, role: &str, picked: usize) {
    cx.update(|cx| {
        let chat = ws.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |_, cx| cx.emit(crate::chat_ui::ChatEvent::AssistantFromMessages { role: role.to_string(), picked }));
    });
    cx.run_until_parked();
    arrived(cx, handle, "assistant-sheet");
}

/// Words typed into the name of the sheet.
fn type_name(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, name: &str) {
    let name = name.to_string();
    with(cx, handle, ws, |ws, window, cx| {
        let field = ws.assistants.sheet.as_ref().expect("the sheet is open").name.clone();
        field.update(cx, |field, cx| field.type_text(&name, window, cx));
    });
    cx.run_until_parked();
}

/// The row of `name` as the file holds it, every key of it: what a build that knows less would still find there.
fn row_of(file: &Path, name: &str) -> serde_json::Value {
    file::load(file).doc.assistants.into_iter().find(|row| row["name"] == name).unwrap_or_else(|| panic!("{name} is in the file"))
}

/// An assistant that has everything that must stay behind when another is made like it: two agents with their models, two Projects that it is allowed in, a conversation that it is tied to, a name
/// that it had before and a key of its row that this build does not know.
fn worn(store: &Store, file: &Path, first: &Path, second: &Path) -> AssistantId {
    let draft = Draft { talks: seat_with("claude", "opus"), works: Some(seat_with("codex", "small")), role: "reviews diffs".into(), ..personal("Mirra") };
    let id = store.create(draft).expect("made");
    for folder in [first, second] {
        let seen = store.read().get(&id).map(|one| one.revision).expect("kept");
        store.allow_folder(&id, seen, folder).expect("allowed");
    }
    let seen = store.read().get(&id).map(|one| one.revision).expect("kept");
    store.rename(&id, "Mira", seen).expect("renamed: the old name is kept for it");
    tie(store, &id, first, "claude", "conv-1");
    let mut doc = file::load(file).doc;
    doc.assistants[0]["private_notes"] = serde_json::json!({ "kept": ["belongs to Mira"] });
    file::save(file, &doc).expect("written");
    let one = store.read().get(&id).cloned().expect("kept");
    assert!(one.allowed.len() == 2 && !one.bindings.is_empty() && !one.former_names.is_empty() && !one.other.is_empty(), "the example has all that must stay behind");
    id
}

/// The Projects of a copy, as the file names them.
fn roots_of(one: &crate::assistants::record::Assistant) -> Vec<String> {
    one.allowed.iter().map(|allowed| allowed.root.clone()).collect()
}

#[gpui_kit::test]
fn making_another_like_an_assistant_keeps_only_its_role_and_agents_through_cancel_refusal_retry_and_restart(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, file) = scene_at(cx, "copy-like");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (first, second, elsewhere) = (project_folder("copy-first"), project_folder("copy-second"), project_folder("copy-elsewhere"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[first.clone(), second.clone(), elsewhere.clone()])));
    let source = worn(&store, &file, &first, &second);
    changed(cx, &ws);
    let kept = std::fs::read(&file).expect("the file is there");
    let mira_row = row_of(&file, "Mira");
    let revision = store.read().get(&source).map(|one| one.revision);
    let panes = counts(cx, &ws);

    // The entry: a press on the line of the menu of the row. The sheet begins with the role and the agents, and with nothing that was given to the example.
    press_like(cx, handle, &ws, &store, &source);
    let (fields, began) = held(cx, &ws).expect("the press opened the sheet");
    assert_eq!(began, Some(Began::Like { name: "Mira".into() }), "and the sheet says whose words they are");
    assert_eq!(
        (fields.role.as_str(), fields.agent.as_str(), fields.model.as_str(), fields.works_agent.as_str(), fields.works_model.as_str()),
        ("reviews diffs", "claude", "opus", "codex", "small")
    );
    assert!(fields.name.is_empty(), "a name is given by the person");
    assert!(fields.folders.is_empty(), "no Project of the example's comes along: {:?}", fields.folders);
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "opening it wrote nothing");

    // An edit that is cancelled: a name, another role, another model and a Project that the example is not allowed in. Cancel writes nothing and opens nothing.
    type_name(cx, handle, &ws, "Wren");
    with(cx, handle, &ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.role = "triages bug reports and asks before it deletes".to_string();
        sheet.fields.model = "sonnet".to_string();
        sheet.fields.folders = vec![elsewhere.clone()];
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    assert!(held(cx, &ws).is_none(), "Cancel put the sheet away");
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "and wrote nothing: the file is the bytes it was");
    assert_eq!(counts(cx, &ws), panes, "no tab or pane came of it");

    // The retry begins again from the example, and none of what was cancelled is in it.
    press_like(cx, handle, &ws, &store, &source);
    let (again, _) = held(cx, &ws).expect("the sheet is open again");
    assert_eq!((again.role.as_str(), again.model.as_str()), ("reviews diffs", "opus"), "what was typed and cancelled is not what the next sheet begins with");
    assert!(again.name.is_empty() && again.folders.is_empty(), "no name and no Project: {again:?}");

    // A refusal: the name of the example is its own, and the sheet keeps everything that was typed and chosen.
    type_name(cx, handle, &ws, "Mira");
    with(cx, handle, &ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.role = "triages bug reports".to_string();
        sheet.fields.works_model = "large".to_string();
        sheet.fields.folders = vec![elsewhere.clone()];
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let (fault, typed) = refused(cx, &ws);
    assert!(fault.is_some(), "the refusal is said in words");
    assert_eq!((typed.name.as_str(), typed.role.as_str(), typed.works_model.as_str(), typed.folders.clone()), ("Mira", "triages bug reports", "large", vec![elsewhere.clone()]), "and what was typed stays");
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "nothing was written by the refusal");

    // The retry: another name, and Create makes ONE assistant (the refusal made none). Its agent is not found, so no Thread is begun: only what was made is looked at.
    found_agents(cx, &ws, &[]);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.assistants.sheet.as_mut().expect("the sheet is open").fields.name = "Wren".to_string();
        ws.save_assistant_sheet(window, cx);
    });
    assert!(held(cx, &ws).is_none(), "made: the sheet is gone");
    assert_eq!(counts(cx, &ws), panes, "and no Thread was begun for it");

    // After a restart: a handle that never saw the window reads the file. Only what the person chose is in the copy.
    let after = store_at(&file).read();
    assert_eq!(after.all().len(), 2, "one assistant was made, not two");
    let wren = after.active().find(|one| one.name == "Wren").expect("Wren is kept");
    assert_ne!(wren.id, source, "an identity of its own");
    assert_eq!(wren.role, "triages bug reports", "the role that was typed");
    assert_eq!((wren.talks.clone(), wren.works.clone()), (seat_with("claude", "opus"), Some(seat_with("codex", "large"))), "the agents of the example, and the model that was changed");
    assert_eq!(wren.scope, Scope::Personal);
    assert_eq!(roots_of(wren), [elsewhere.to_string_lossy().to_string()], "allowed in the one Project that the person chose, and in neither of the example's");
    assert!(wren.bindings.is_empty() && wren.former_names.is_empty() && wren.other.is_empty() && wren.archived.is_none(), "none of its conversations, names or unknown keys");
    let row = row_of(&file, "Wren");
    let keys: Vec<&str> = row.as_object().expect("a row").keys().map(String::as_str).collect();
    assert!(!keys.contains(&"private_notes") && !keys.contains(&"bindings") && !keys.contains(&"former_names"), "the row holds none of them either: {keys:?}");
    assert!(!file.parent().expect("a folder").join("assistant-homes").exists(), "a copy that has a Project is given no folder of its own");
    assert_eq!(row_of(&file, "Mira"), mira_row, "the example is exactly what it was, with its unknown key");
    assert_eq!(after.get(&source).map(|one| one.revision), revision, "and its revision did not move: nothing in it was changed");

    // Its first Thread begins on its own: nothing of the example's conversation is resumed or told.
    found_agents(cx, &ws, &["claude"]);
    changed(cx, &ws);
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(wren.id.as_str(), cx));
    let Act::Begin { line, talks, .. } = act else { panic!("a copy has no conversation: a press on it begins its Thread") };
    assert_eq!(talks, seat_with("claude", "opus"));
    assert!(!line.contains("conv-1") && !line.contains("reviews"), "no word of the example's conversation or of its role goes with it: {line}");
}

#[gpui_kit::test]
fn making_an_assistant_from_picked_messages_keeps_only_the_proposed_role_through_cancel_refusal_retry_and_restart(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, file) = scene_at(cx, "copy-messages");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (here, other) = (project_folder("copy-here"), project_folder("copy-there"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[here.clone(), other.clone()])));
    // An assistant of the person's that is there already, and a Thread with words half written in it, where the messages were picked.
    let mira = worn(&store, &file, &here, &other);
    changed(cx, &ws);
    thread_in(cx, handle, &ws, SOURCE, &here);
    let chat = ws.read_with(cx, |ws, _| ws.panes[&SOURCE].chat.clone()).expect("the pane is a Thread");
    with(cx, handle, &ws, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx)));
    let kept = std::fs::read(&file).expect("the file is there");
    let mira_row = row_of(&file, "Mira");
    let panes = counts(cx, &ws);

    // The entry: the card of the range tells the window the words. The sheet begins with them, the agent of the Thread and the Project of its folder, as one for a plain new assistant does.
    press_from_messages(cx, handle, &ws, SOURCE, "triages bug reports every morning", 2);
    let (fields, began) = held(cx, &ws).expect("the sheet is open");
    assert_eq!(began, Some(Began::Messages { picked: 2 }));
    assert_eq!((fields.role.as_str(), fields.agent.as_str(), fields.model.as_str(), fields.works_agent.as_str()), ("triages bug reports every morning", "claude", "", ""));
    assert!(fields.name.is_empty() && fields.folders == vec![here.clone()], "no name, and the Project of the folder it was asked in: {fields:?}");

    // An edit that is cancelled leaves the file as it was, and the Thread as it was.
    type_name(cx, handle, &ws, "Wren");
    with(cx, handle, &ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.role = "answers my email".to_string();
        sheet.fields.model = "sonnet".to_string();
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    assert!(held(cx, &ws).is_none());
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "nothing was written");
    assert_eq!(counts(cx, &ws), panes, "and nothing was opened");
    assert_eq!(chat.read_with(cx, |chat, cx| chat.draft(cx)), "half a thought", "what was half written in the Thread is still there");

    // The same card is pressed again: the same words, and none of what was cancelled.
    press_from_messages(cx, handle, &ws, SOURCE, "triages bug reports every morning", 2);
    let (again, _) = held(cx, &ws).expect("the sheet is open again");
    assert_eq!((again.role.as_str(), again.model.as_str()), ("triages bug reports every morning", ""));
    assert!(again.name.is_empty());

    // A name that is taken refuses it and keeps what was typed; then the person chooses another Project than the one that was shown, and another name.
    type_name(cx, handle, &ws, "Mira");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let (fault, typed) = refused(cx, &ws);
    assert!(fault.is_some(), "the refusal is said");
    assert_eq!((typed.name.as_str(), typed.role.as_str()), ("Mira", "triages bug reports every morning"), "and what was typed stays");
    assert_eq!(std::fs::read(&file).expect("the file is there"), kept, "nothing was written by the refusal");
    found_agents(cx, &ws, &[]);
    with(cx, handle, &ws, |ws, window, cx| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.name = "Wren".to_string();
        sheet.fields.folders = vec![other.clone()];
        ws.save_assistant_sheet(window, cx);
    });
    assert!(held(cx, &ws).is_none(), "made");

    // After a restart: the copy has the words and what the person chose, and nothing of the Thread or of any other assistant.
    let after = store_at(&file).read();
    assert_eq!(after.all().len(), 2, "one assistant was made, not two");
    let wren = after.active().find(|one| one.name == "Wren").expect("Wren is kept");
    assert_eq!((wren.role.as_str(), wren.talks.clone(), wren.works.clone()), ("triages bug reports every morning", crate::testkit::assistants::seat("claude"), None));
    assert_eq!(wren.scope, Scope::Personal);
    assert_eq!(roots_of(wren), [other.to_string_lossy().to_string()], "allowed in the one Project that was chosen, and not in the one that the sheet began with");
    assert!(wren.bindings.is_empty() && wren.former_names.is_empty() && wren.other.is_empty(), "the conversation of the Thread that the messages were picked in is not tied to it");
    assert_eq!(row_of(&file, "Mira"), mira_row, "the assistant that was there is exactly what it was");
    assert!(after.get(&mira).is_some_and(|one| one.is_active()));
    assert_eq!(counts(cx, &ws), panes, "no Thread was begun, and the Thread of the messages is still the one in front");
    assert_eq!(chat.read_with(cx, |chat, cx| chat.draft(cx)), "half a thought");
}

#[gpui_kit::test]
fn a_copy_does_not_begin_with_a_project_that_the_example_is_allowed_in_where_the_person_stands_in_it(cx: &mut TestAppContext) {
    let (opened, store, _file) = scene_at(cx, "copy-stand-in");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (own, shared, strange) = (project_folder("copy-own"), project_folder("copy-shared"), project_folder("copy-strange"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[own.clone(), shared.clone(), strange.clone()])));
    // One that is a Project's own, and one that is the person's and allowed in two Projects.
    let kit = store.create(of_project("Kit", &own.to_string_lossy())).expect("made");
    let mira = store.create(personal("Mira")).expect("made");
    for folder in [&own, &shared] {
        let seen = store.read().get(&mira).map(|one| one.revision).expect("kept");
        store.allow_folder(&mira, seen, folder).expect("allowed");
    }
    changed(cx, &ws);

    // Standing in the Project that the example is allowed in: nothing of it is chosen for the copy.
    stand_in(cx, &ws, &own);
    for (example, name) in [(&kit, "Kit"), (&mira, "Mira")] {
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(example.clone(), window, cx));
        let (fields, _) = held(cx, &ws).expect("the sheet is open");
        assert!(fields.folders.is_empty(), "{name}: the person stands in a Project that it is allowed in, and the copy begins with none: {:?}", fields.folders);
        with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));
    }
    // The other Project that Mira is allowed in is the same.
    stand_in(cx, &ws, &shared);
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(mira.clone(), window, cx));
    assert!(held(cx, &ws).expect("the sheet is open").0.folders.is_empty(), "so is every Project that it is allowed in");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));

    // Standing in a Project that it is not allowed in: the sheet begins with it, as a plain new assistant's does, and the person's own choice of any Project is still theirs.
    stand_in(cx, &ws, &strange);
    for (example, name) in [(&kit, "Kit"), (&mira, "Mira")] {
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(example.clone(), window, cx));
        assert_eq!(held(cx, &ws).expect("the sheet is open").0.folders, vec![strange.clone()], "{name}: a Project that it is not allowed in begins the sheet");
        with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));
    }
    // A plain new assistant keeps the Project of where the person stands, in either place.
    stand_in(cx, &ws, &own);
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    assert_eq!(held(cx, &ws).expect("the sheet is open").0.folders, vec![own.clone()], "a plain new assistant begins with the Project of the folder that they are in");
}

#[gpui_kit::test]
fn the_only_project_the_window_lists_is_chosen_for_a_plain_new_assistant_and_not_for_a_copy_of_one_that_has_it(cx: &mut TestAppContext) {
    let (opened, store, _file) = scene_at(cx, "copy-sole");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (only, apart) = (project_folder("copy-only"), project_folder("copy-apart"));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&only))));
    let kit = store.create(of_project("Kit", &only.to_string_lossy())).expect("made");
    let wren = store.create(personal("Wren")).expect("made");
    let seen = store.read().get(&wren).map(|one| one.revision).expect("kept");
    store.allow_folder(&wren, seen, &apart).expect("allowed in a Project that the window does not list");
    changed(cx, &ws);

    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    assert_eq!(held(cx, &ws).expect("the sheet is open").0.folders, vec![only.clone()], "a plain new assistant: the one Project that the window knows is chosen");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));

    // A copy of the assistant that has that Project does not begin with it: the person chooses it, and it is the same list.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(kit.clone(), window, cx));
    assert!(held(cx, &ws).expect("the sheet is open").0.folders.is_empty(), "the one Project is the example's own, so it is not chosen for the copy");
    with(cx, handle, &ws, |ws, window, cx| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.name = "Pine".to_string();
        ws.save_assistant_sheet(window, cx);
    });
    assert!(refused_with(cx, &ws), "so a Project's assistant is not made until the person says where");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));

    // A copy of one that is allowed in another Project begins with the one Project that the window lists.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(wren.clone(), window, cx));
    assert_eq!(held(cx, &ws).expect("the sheet is open").0.folders, vec![only.clone()], "the example has none of the Projects that the window lists");
}

/// Whether the open sheet says that it was refused.
fn refused_with(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().is_some_and(|sheet| sheet.fault.is_some()))
}

#[gpui_kit::test]
fn the_private_folder_of_an_example_is_never_the_folder_of_its_copy(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, file) = scene_at(cx, "copy-home");
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[])));
    // An assistant that works in no Project of the person's: it has a folder of its own, with something in it.
    let mira = store.create(personal("Mira")).expect("made");
    assert!(crate::assistants::sheet::settle_home(&store, &mira).expect("settled"), "it was given a folder of its own");
    let home = store.home_of(&mira, "Mira");
    std::fs::write(home.join("notes.txt"), "what Mira keeps to itself").expect("written");
    let mira_row = row_of(&file, "Mira");
    changed(cx, &ws);

    // The person stands in that folder (it is where the Thread of Mira is), and asks for another like it, and for an assistant from messages picked there.
    thread_in(cx, handle, &ws, SOURCE, &home);
    press_like(cx, handle, &ws, &store, &mira);
    assert!(held(cx, &ws).expect("the sheet is open").0.folders.is_empty(), "the folder of its own is no Project: the copy begins with none");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));
    press_from_messages(cx, handle, &ws, SOURCE, "keeps my notes in order", 1);
    let (from_messages, began) = held(cx, &ws).expect("the sheet is open");
    assert_eq!(began, Some(Began::Messages { picked: 1 }));
    assert!(from_messages.folders.is_empty(), "nor does one made from the messages of that Thread: {:?}", from_messages.folders);
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_sheet(window, cx));

    // Made with no Project, the copy is given a folder of its own, and it is another one.
    press_like(cx, handle, &ws, &store, &mira);
    found_agents(cx, &ws, &[]);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.assistants.sheet.as_mut().expect("the sheet is open").fields.name = "Wren".to_string();
        ws.save_assistant_sheet(window, cx);
    });
    assert!(held(cx, &ws).is_none(), "made");
    let after = store_at(&file).read();
    let wren = after.active().find(|one| one.name == "Wren").expect("Wren is kept");
    let wren_home = store.home_of(&wren.id, "Wren");
    assert_ne!(wren_home, home, "a folder of its own");
    assert!(wren_home.is_dir() && std::fs::read_dir(&wren_home).expect("a folder").next().is_none(), "made for it, and empty: no file of the example's is in it");
    assert_eq!(wren.allowed.len(), 1);
    assert!(is_home(&wren.allowed[0].root), "allowed in its folder of its own and in nothing else");
    assert_eq!(PathBuf::from(&wren.allowed[0].root), crate::os_fs::canonical(&wren_home).expect("it is there"), "and that folder is its own");
    assert!(!wren.allowed[0].root.contains(mira.as_str()), "not the example's");
    assert_eq!(std::fs::read_to_string(home.join("notes.txt")).expect("still there"), "what Mira keeps to itself", "the folder of the example is as it was");
    assert_eq!(row_of(&file, "Mira"), mira_row, "and so is the example");
}
