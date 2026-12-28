//! The folder that Cursio made for an assistant that works in no Project (`assistants::store::is_home`), as every place that names it says it: the folder line of the head of its Thread, the chip of the
//! chain over the field, and the card of its decisions in both of its views. They say what the folder is, in one set of words, and never its path, which holds an id that means nothing to a person, or the
//! name it has on the disk, which is the name the assistant had when the folder was made and is not moved when it is renamed (its agent keeps its conversations by the place). That holds when the
//! assistant was just made, once it was renamed, when it is brought back after the app was closed and opened again, and where a Project that it had was taken back. A real window of GPUI's test
//! platform with stand-in panes; the assistants and their decisions are kept in files of the test's own and no agent is started.
//! The lists that name a folder by its last part (the Sessions, the search, the list of folders of the chip) call it what the assistant is called now (`assistant_folder_names.rs`).

use super::assistant_notes::{View, nothing_kept_words};
use super::assistant_notes_background::{add_words, first_talk_words};
use super::assistants::Act;
use super::assistants_tests::{changed, counts, found_agents, project_folder, scene, tie, with};
use super::goto::Heard;
use super::page_pickers::FolderLine;
use super::pane_view::place_beside;
use super::profile_tab::NoProgramsOnPath;
use super::tab_list_rows_tests::open;
use super::*;
use crate::assistant_memory::context::Use;
use crate::assistant_memory::scope::Anchor;
use crate::assistant_memory::store::Memory;
use crate::assistant_space::{Tab as PageTab, View as PageView};
use crate::assistants::id::{AssistantId, BindingId, ProjectId};
use crate::assistants::record::Draft;
use crate::assistants::store::{Store, is_home};
use crate::chat::{Event, How, Input, Item};
use crate::chat_ui::ChatView;
use crate::open_door::Said;
use crate::projects::Recents;
use crate::testkit::acp::capture_rows::{Rig, Step};
use crate::testkit::assistants::{of_project, personal, place, store_at};
use crate::testkit::steps::settle;
use crate::vendors::VendorId;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use serde_json::{Value, json};
use std::path::Path;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const TAB: PaneId = 9771;
const NEXT: PaneId = 9772;
const FIRST: PaneId = 9775;
const AGAIN: PaneId = 9776;

/// The decisions of this test, kept in a file of its own that the window is told to use, so that a card never reads the person's.
fn kept_in(cx: &mut TestAppContext, ws: &Entity<Workspace>, tag: &str) -> Memory {
    let dir = crate::testkit::scratch::fresh(&format!("own-folder-memory-{tag}"));
    let memory = Memory::at(crate::assistant_memory::file::place_in(&dir)).with_clock(|| 1_000);
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.memory = memory.clone()));
    memory
}

/// A decision that the person said yes to for the assistant in its Project, as the card keeps it.
fn keep(store: &Store, memory: &Memory, id: &AssistantId, project: &ProjectId, words: &str) {
    let at = Anchor::check(&store.read(), id, project).expect("the assistant is allowed in the Project");
    memory.change(|book, moment| book.save(&at, words, None, moment)).expect("kept");
}

/// Words typed in the name of the sheet that is open.
fn type_name(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, name: &str) {
    let name = name.to_string();
    with(cx, handle, ws, |ws, window, cx| {
        let field = ws.assistants.sheet.as_ref().expect("the sheet is open").name.clone();
        field.update(cx, |field, cx| field.type_text(&name, window, cx));
    });
    cx.run_until_parked();
}

fn press_save(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    with(cx, handle, ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
}

/// The sheet that changes the assistant `id` is opened, its name is made `name`, and the change is saved.
fn rename(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, id: &AssistantId, name: &str) {
    changed(cx, ws);
    let (id, name) = (id.clone(), name.to_string());
    with(cx, handle, ws, move |ws, window, cx| ws.open_assistant_sheet(Some(id), window, cx));
    with(cx, handle, ws, move |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.name = name);
    press_save(cx, handle, ws);
}

/// The assistant of this name that is in use, and the folder that it is allowed in where that is one alone.
fn the_one_named(store: &Store, name: &str) -> (AssistantId, Vec<String>) {
    let kept = store.read();
    let mut found = kept.active().filter(|one| one.name == name);
    let one = found.next().expect("the assistant is kept");
    assert!(found.next().is_none(), "one assistant of the name {name}");
    (one.id.clone(), one.allowed.iter().map(|allowed| allowed.root.clone()).collect())
}

/// The window has no Project to list, so that an assistant made or pressed with none is given a folder of its own and nothing is asked.
fn no_projects(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[])));
}

/// What the head, the chip and the card say of the folder that the Thread in `pane` of the assistant `id` works in: all of them the words for the folder of its own, and none its path or a name.
fn is_called_its_own_folder(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, id: &AssistantId, pane: PaneId, when: &str) {
    let words = tr!("Its own folder");
    // The folder line of the head, made of what the pane's terminal says of where it is (`pane_view`).
    let head = cx.update(|cx| {
        let terminal = ws.read(cx).panes[&pane].terminal.clone();
        let terminal = terminal.read(cx);
        place_beside(&terminal.heading(), crate::given_folders::head_place(terminal.short_dir(), &terminal.also_in()))
    });
    assert_eq!(head.as_deref(), Some(words), "{when}: the head says what the folder is, and not its path");
    // The chip of the chain over the field.
    let chat = cx.update(|cx| ws.read(cx).panes[&pane].chat.clone()).unwrap_or_else(|| panic!("{when}: the pane holds a Thread"));
    let chip = cx.update(|cx| chat.read(cx).where_folder(cx));
    assert_eq!(chip.as_deref(), Some(words), "{when}: the chip says the same");
    // The card of the decisions, in both views.
    for view in [View::Decisions, View::Background] {
        let id = id.clone();
        with(cx, handle, ws, move |ws, window, cx| ws.open_assistant_notes(id, view, window, cx));
        cx.run_until_parked();
        let card = ws.read_with(cx, |ws, _| {
            ws.assistants.notes.card.as_ref().map(|card| (card.in_its_own_folder(), card.works_in_its_own_folder(), card.place_names(), card.work_place().map(|(_, name)| name.to_string())))
        });
        let (own, works_own, names, work) = card.unwrap_or_else(|| panic!("{when}: the card is open"));
        assert!(own && works_own, "{when}: the card knows that the place it shows is the folder of its own, in both views");
        assert_eq!(names, [words], "{when}: its one chip says what the folder is");
        assert_eq!(work.as_deref(), Some(words), "{when}: what the background work is made in is called the same, and not by the name of the folder");
    }
}

#[gpui_kit::test]
fn a_helper_made_with_no_project_is_called_its_own_folder_by_the_head_the_chip_and_the_card_and_is_so_once_renamed_and_brought_back(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "own-name", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    no_projects(cx, &ws);
    let _memory = kept_in(cx, &ws, "own-name");
    let before = counts(cx, &ws);

    // Made by the sheet with no Project: its folder of its own is made, and its Thread opens in it.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    type_name(cx, handle, &ws, "Mira");
    press_save(cx, handle, &ws);
    let (id, roots) = the_one_named(&store, "Mira");
    assert!(roots.len() == 1 && is_home(&roots[0]), "allowed in its folder of its own alone: {roots:?}");
    let home = roots[0].clone();
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and its Thread is open");
    let pane = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("its Thread is in front");
    is_called_its_own_folder(cx, handle, &ws, &id, pane, "just made");

    // Renamed by the sheet that changes it: the folder is not moved, nor another made, and nothing says the old name or the new one for it.
    rename(cx, handle, &ws, &id, "Robin");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()), "the sheet goes");
    let (renamed, roots) = the_one_named(&store, "Robin");
    assert_eq!((renamed, roots), (id.clone(), vec![home.clone()]), "the same assistant under its new name, allowed in the same folder and no other");
    let leaves = std::fs::read_dir(Path::new(&home).parent().expect("the folder of its id")).expect("there").count();
    assert_eq!(leaves, 1, "no second folder was made for the new name");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "a change opens no Thread");
    is_called_its_own_folder(cx, handle, &ws, &id, pane, "renamed");

    // Brought back from another tab: the press goes to the Thread that is open, which is in the same folder, and it is called the same.
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    let said = with(cx, handle, &ws, |ws, window, cx| ws.talk_to_assistant(id.as_str(), window, cx));
    assert!(matches!(said, Said::Went), "its Thread comes to the front");
    assert_eq!(ws.read_with(cx, |ws, _| ws.front_pane_for_test()), Some(pane), "the one that was open, and not another");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "so none was made");
    is_called_its_own_folder(cx, handle, &ws, &id, pane, "brought back");
}

#[gpui_kit::test]
fn a_new_assistant_does_not_inherit_the_private_folder_of_the_one_in_front(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "own-second", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    no_projects(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    type_name(cx, handle, &ws, "Ada");
    press_save(cx, handle, &ws);
    let (ada, folders) = the_one_named(&store, "Ada");
    let own = PathBuf::from(&folders[0]);
    assert_eq!(crate::assistants::store::owner_of_home(&folders[0]), Some(ada));
    let front = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).unwrap();
    let terminal = cx.update(|cx| ws.read(cx).panes[&front].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(own.clone())));
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[own])));
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().unwrap().fields.folders.is_empty()));
    type_name(cx, handle, &ws, "Bea");
    press_save(cx, handle, &ws);
    let (bea, folders) = the_one_named(&store, "Bea");
    assert_eq!(folders.len(), 1);
    assert_eq!(crate::assistants::store::owner_of_home(&folders[0]), Some(bea));
}

#[gpui_kit::test]
fn after_the_app_is_opened_again_a_renamed_helper_goes_back_to_the_same_folder_of_its_own_under_its_new_name_and_it_is_called_what_it_is(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let file = place("own-restart");
    let (id, home) = {
        let opened = open(cx, &[(TAB, "one")], false);
        let store = store_at(&file);
        cx.update(|cx| opened.2.update(cx, |ws, _| ws.assistants.store = store.clone()));
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude"]);
        no_projects(cx, &ws);
        let _memory = kept_in(cx, &ws, "own-restart-before");
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
        type_name(cx, handle, &ws, "Mira");
        press_save(cx, handle, &ws);
        let (id, roots) = the_one_named(&store, "Mira");
        assert!(roots.len() == 1 && is_home(&roots[0]), "allowed in its folder of its own alone: {roots:?}");
        // Its agent said which conversation it is, so that it can be gone back to.
        tie(&store, &id, Path::new(&roots[0]), "claude", "conv-own");
        rename(cx, handle, &ws, &id, "Robin");
        assert_eq!(the_one_named(&store, "Robin").0, id, "renamed");
        (id, roots[0].clone())
    };

    // The app was closed and opened again: a new window, the same file.
    let opened = open(cx, &[(NEXT, "one")], false);
    let store = store_at(&file);
    cx.update(|cx| opened.2.update(cx, |ws, _| ws.assistants.store = store.clone()));
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let _memory = kept_in(cx, &ws, "own-restart-after");
    changed(cx, &ws);
    let act = ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
    let Act::Resume { past, name, .. } = act else { panic!("it goes back to its conversation") };
    assert_eq!((past.id.as_str(), name.as_str(), past.title.as_str()), ("conv-own", "Robin", "Robin"), "under the name it has now");
    let same = |a: &Path, b: &Path| a.canonicalize().unwrap_or(a.to_path_buf()) == b.canonicalize().unwrap_or(b.to_path_buf());
    assert!(same(&past.cwd, Path::new(&home)), "in the folder that it always had, and not in one made for its new name: {:?}", past.cwd);
    let words = tr!("Its own folder");
    assert_eq!(place_beside(&name, Some(past.cwd.to_string_lossy().into_owned())).as_deref(), Some(words), "and the head of that Thread says what the folder is");

    // The card of its decisions says the same in the window that was opened again.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_notes(id.clone(), View::Decisions, window, cx));
    cx.run_until_parked();
    let names = ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref().map(|card| (card.in_its_own_folder(), card.place_names())));
    assert_eq!(names, Some((true, vec![words.to_string()])));
}

#[gpui_kit::test]
fn a_helper_whose_project_was_taken_back_is_called_its_own_folder_and_its_card_names_the_project_nowhere_but_in_what_is_out_of_reach(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "own-revoked", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    no_projects(cx, &ws);
    let memory = kept_in(cx, &ws, "own-revoked");
    let root = project_folder("own-revoked");
    let wren = store.create(Draft { allowed: of_project("Wren", &root.to_string_lossy()).allowed, ..personal("Wren") }).expect("made");
    changed(cx, &ws);
    let project = store.read().get(&wren).map(|one| one.allowed[0].project.clone()).expect("allowed in the Project");
    keep(&store, &memory, &wren, &project, "Use the linter of the Project");
    let label = ws.read_with(cx, |ws, _| ws.config.project_label(&root));
    let card = |cx: &mut TestAppContext| {
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_notes(wren.clone(), View::Decisions, window, cx));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref().map(|card| (card.in_its_own_folder(), card.place_names(), card.shown().len())))
    };
    assert_eq!(card(cx), Some((false, vec![label.clone()], 1)), "while it is allowed in the Project the card names the Project and holds its decision");

    // The sheet that changes it takes the Project back and leaves none: the folder of its own is made, and is no Project that was ever named.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(wren.clone()), window, cx));
    with(cx, handle, &ws, |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.folders.clear());
    press_save(cx, handle, &ws);
    let (_, roots) = the_one_named(&store, "Wren");
    assert!(roots.len() == 1 && is_home(&roots[0]), "allowed in its folder of its own alone, and not in the Project that was taken back: {roots:?}");
    let words = tr!("Its own folder");
    let (own, names, kept) = card(cx).expect("the card is open");
    assert!(own, "the place it shows is the folder of its own");
    assert_eq!(names, [words], "its chips are that folder, and the Project that was taken back is not among them");
    assert!(!names.contains(&label), "{names:?}");
    assert_eq!(kept, 0, "what was decided in the Project is the Project's: it is not held under the folder of its own");

    // The Thread that it is opened in now is in the folder of its own, and every place says so.
    let said = with(cx, handle, &ws, |ws, window, cx| ws.talk_to_assistant(wren.as_str(), window, cx));
    assert!(matches!(said, Said::Opened), "its Thread opens");
    let pane = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("its Thread is in front");
    assert_ne!(pane, TAB, "a Thread of its own");
    is_called_its_own_folder(cx, handle, &ws, &wren, pane, "after the Project was taken back");
}

// MENDED TO THE NEW FACT: the tab of an assistant's Thread was called by the assistant's name, which put a second `Mira` in the list under the assistant's own row. It is called as any Thread is (by what its
// agent says it is, with the folder's name under it), so a rename of the helper has no tab name to follow, and a name that the person gave a tab is still theirs.
#[gpui_kit::test]
fn the_tab_of_an_open_thread_of_a_helper_is_called_as_any_thread_is_and_a_rename_of_the_helper_leaves_every_tab_alone(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "own-tab", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    no_projects(cx, &ws);
    let _memory = kept_in(cx, &ws, "own-tab");
    let mira = store.create(personal("Mira")).expect("made");
    changed(cx, &ws);
    let said = with(cx, handle, &ws, |ws, window, cx| ws.talk_to_assistant(mira.as_str(), window, cx));
    assert!(matches!(said, Said::Opened), "its Thread opens in the folder of its own");
    let pane = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("its Thread is in front");
    let tab_of_thread = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.tab_of_pane(pane).and_then(|ix| ws.tabs[ix].name.clone()));
    let other_tab = ws.read_with(cx, |ws, _| ws.tabs[0].name.clone());
    assert_eq!(tab_of_thread(cx), None, "its tab has no name of its own: it is not called `Mira`, which is the name of the row above the list");
    let label = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.tab_of_pane(pane).map(|ix| ws.tab_label_plain(ix, cx)));
    assert_ne!(label(cx).map(|(name, _)| name).as_deref(), Some("Mira"), "and the list does not say the assistant twice");

    rename(cx, handle, &ws, &mira, "Robin");
    assert_eq!(tab_of_thread(cx), None, "a rename of the helper gives the tab no name");
    assert_eq!(ws.read_with(cx, |ws, _| ws.tabs[0].name.clone()), other_tab, "and no other tab is touched");

    // The person called the tab something else: a rename of the helper is not theirs to undo.
    with(cx, handle, &ws, |ws, _, _| {
        if let Some(ix) = ws.tab_of_pane(pane) {
            ws.tabs[ix].name = Some("my own words".to_string());
        }
    });
    rename(cx, handle, &ws, &mira, "Wren");
    assert_eq!(the_one_named(&store, "Wren").0, mira, "renamed again");
    assert_eq!(tab_of_thread(cx).as_deref(), Some("my own words"), "the tab keeps what the person called it");
}

#[test]
fn the_lines_of_the_card_that_name_the_place_say_the_folder_of_its_own_for_what_it_is_and_a_project_by_its_name() {
    // The folder of its own is no Project that the person named, and its name on the disk is not the assistant's now: no line calls it a Project or names it.
    for (own, project) in [(add_words(true, "Mira"), add_words(false, "alpha")), (first_talk_words(true).to_string(), first_talk_words(false).to_string()), (nothing_kept_words(true).to_string(), nothing_kept_words(false).to_string())] {
        assert_ne!(own, project, "the folder of its own has a line of its own");
        assert!(!own.contains("Mira"), "{own}");
    }
    assert!(add_words(false, "alpha").contains("alpha"), "a Project is named by its folder, as it was");
    assert!(!add_words(true, "alpha").contains("alpha"), "and the folder of its own is not");
}

/// A session of an agent in `folder`, as the search was told of it.
fn heard_in(folder: &str) -> Heard {
    let past = crate::sessions::Past {
        product: crate::sessions::Product::Claude,
        id: "own-lists-session".into(),
        title: "Write the release notes".into(),
        cwd: std::path::PathBuf::from(folder),
        at: std::time::SystemTime::now(),
        file: None,
        named: false,
        archived: false,
    };
    Heard { past, root: std::path::PathBuf::from(folder) }
}

/// What the lists of the window call `folder`, where the Thread in `pane` works and the search was told of a session: the Sessions (`folder_label`), what a row of the search says of its place, and the chip's own line of the list of folders.
fn lists_call(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, folder: &str, pane: PaneId) -> (String, String, String) {
    let heard = heard_in(folder);
    with(cx, handle, ws, move |ws, _, _| ws.goto.set_test_heard(vec![heard]));
    let sessions = ws.read_with(cx, |ws, _| ws.folder_label(Path::new(folder)));
    let search = ws.read_with(cx, |ws, cx| ws.session_entries(cx).first().and_then(|entry| entry.detail.clone())).unwrap_or_default();
    let picker = ws
        .read_with(cx, |ws, cx| ws.folder_plan(Some(pane), cx).into_iter().find_map(|line| if let FolderLine::Folder { name, ticked: true, .. } = line { Some(name) } else { None }))
        .unwrap_or_default();
    (sessions, search, picker)
}

#[gpui_kit::test]
fn a_helper_that_is_renamed_is_called_by_its_new_name_in_the_sessions_the_search_and_the_list_of_folders_and_a_project_that_is_taken_back_and_put_again_is_called_what_it_is(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "own-lists", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    no_projects(cx, &ws);
    let _memory = kept_in(cx, &ws, "own-lists");
    let root = project_folder("own-lists");
    let wren = store.create(Draft { allowed: of_project("Wren", &root.to_string_lossy()).allowed, ..personal("Wren") }).expect("made");
    changed(cx, &ws);
    let project = ws.read_with(cx, |ws, _| ws.config.project_label(&root));
    let project_is_called = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.folder_label(&root));
    assert_eq!(project_is_called(cx), project, "the premise: a Project is called by its own name, and no assistant has a say in it");

    // The sheet takes the Project back and leaves none: the folder of its own is made, and the Thread that it opens in is there.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(wren.clone()), window, cx));
    with(cx, handle, &ws, |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.folders.clear());
    press_save(cx, handle, &ws);
    let (_, roots) = the_one_named(&store, "Wren");
    assert!(roots.len() == 1 && is_home(&roots[0]), "allowed in its folder of its own alone: {roots:?}");
    let home = roots[0].clone();
    let said = with(cx, handle, &ws, |ws, window, cx| ws.talk_to_assistant(wren.as_str(), window, cx));
    assert!(matches!(said, Said::Opened), "its Thread opens");
    let pane = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("its Thread is in front");
    let (sessions, search, picker) = lists_call(cx, handle, &ws, &home, pane);
    assert_eq!((sessions.as_str(), picker.as_str()), ("Wren", "Wren"), "made as Wren: the folder ends in its name, and the lists say it");
    assert!(search.contains(" \u{b7} Wren \u{b7} "), "{search}");
    assert_eq!(project_is_called(cx), project, "the Project that was taken back is called what it is");

    // Renamed by the sheet: the folder is where it was and ends in the old name, and no list says that name now.
    rename(cx, handle, &ws, &wren, "Robin");
    let (id, roots) = the_one_named(&store, "Robin");
    assert_eq!((id, roots), (wren.clone(), vec![home.clone()]), "the same assistant, allowed in the same folder and no other");
    let leaves = std::fs::read_dir(Path::new(&home).parent().expect("the folder of its id")).expect("there").count();
    assert_eq!(leaves, 1, "no second folder was made for the new name");
    let (sessions, search, picker) = lists_call(cx, handle, &ws, &home, pane);
    assert_eq!((sessions.as_str(), picker.as_str()), ("Robin", "Robin"), "the Sessions and the list of folders say the name it has now");
    assert!(search.contains(" \u{b7} Robin \u{b7} ") && !search.contains("Wren"), "{search}");
    is_called_its_own_folder(cx, handle, &ws, &wren, pane, "renamed and listed");
    assert_eq!(project_is_called(cx), project, "and the Project is called what it is");

    // The Project is put back: the folder of its own stays beside it (a change of the Projects leaves it) and keeps the sessions that were made in it, called by the name now, and the Project is called what it is.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(wren.clone()), window, cx));
    let again = root.clone();
    with(cx, handle, &ws, move |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.folders = vec![again]);
    press_save(cx, handle, &ws);
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()), "the sheet goes");
    let (id, roots) = the_one_named(&store, "Robin");
    assert_eq!(id, wren, "the same assistant");
    assert!(roots.len() == 2 && roots.contains(&home), "allowed in the Project and in the folder of its own: {roots:?}");
    let (sessions, search, picker) = lists_call(cx, handle, &ws, &home, pane);
    assert_eq!((sessions.as_str(), picker.as_str()), ("Robin", "Robin"), "the folder is still called by the name it has now");
    assert!(search.contains(" \u{b7} Robin \u{b7} "), "{search}");
    assert_eq!(project_is_called(cx), project, "and the Project that is put back is called what it is, and not by the assistant");
    let leaves = std::fs::read_dir(Path::new(&home).parent().expect("the folder of its id")).expect("there").count();
    assert_eq!(leaves, 1, "still the one folder");
}

#[gpui_kit::test]
fn the_window_of_another_computer_calls_no_folder_by_an_assistant_of_this_mac(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "own-lists-remote", &[(TAB, "one")]);
    let (_guard, _handle, ws, _clock) = opened;
    let id = store.create(personal("Mira")).expect("made");
    assert_eq!(crate::assistants::sheet::settle_home(&store, &id), Ok(true), "its folder of its own is made");
    let home = store.home_of(&id, "Mira");
    store.rename(&id, "Robin", store.read().get(&id).expect("kept").revision).expect("renamed");
    changed(cx, &ws);
    assert_eq!(ws.read_with(cx, |ws, _| (ws.home_name_of(&home), ws.home_names().len())), (Some("Robin".to_string()), 1), "this Mac's window knows whose folder it is");
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = Some("far".to_string())));
    changed(cx, &ws);
    let (name, known, label) = ws.read_with(cx, |ws, _| (ws.home_name_of(&home), ws.home_names().len(), ws.folder_label(&home)));
    assert_eq!((name, known), (None, 0), "the assistants are this Mac's: another Computer's window has none to name a folder by");
    assert_eq!(label, "Mira", "a folder that it lists is called as it is on the disk");
}

// ---- one journey: no Project, a helper made by its sheet, its first message, and a window opened again
//
// The pieces are the window's own (the sheet, the page of the helper, the Thread, the files of the helpers and of their decisions) and the adapter's own: the engine that `cursio acp` runs, which is given what
// the Thread said and answers as an agent does, from a stand-in agent that is lines in a test and no program. The seams are these. The pane of a Thread is a stand-in: nothing is started, so what the Thread
// says to its adapter is read from `ChatView::said_so` and handed to the engine by the test, and what the engine tells the Thread is told to its pane as JSON events (`Terminal::hears`, the pipe's own
// encoding); the pipe between the two programs is the one thing not run. The rule is kept as the card keeps it (`Book::save`), not by pressing the card's buttons. The task is the first message of the
// Thread and its result is the agent's answer to it; work that the helper hands to another agent has its own tests (`workspace/delegate/tests`).

/// The conversation that the stand-in agent opens, and the words of the journey: what the person asks, the rule that they kept before they asked it, and what the agent answers.
const SESSION: &str = "own-journey-session";
const ASK: &str = "check the parser";
const RULE: &str = "Keep the answers under ten lines";
const ANSWER: &str = "Two inputs fail: the empty one and the long one.";

/// A window of Cursio started over the files that `store` and `memory` keep, with no Project to list, Claude Code on the path and nothing started. What it holds while it runs is put away in the order in
/// which a test puts away its own: the window's model first, the clock, the window and the program lookup after it.
struct Run {
    handle: AnyWindowHandle,
    ws: Entity<Workspace>,
    _holds: Vec<Box<dyn std::any::Any>>,
}

fn started(cx: &mut TestAppContext, tag: &str, first: PaneId, store: &Store, memory: &Memory) -> Run {
    let no_path = NoProgramsOnPath::new();
    let link = crate::terminal::pretend_link_up();
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("own-journey-{tag}"));
    let opened = open(cx, &[(first, "one")], false);
    let (guard, handle, ws, clock) = opened;
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.assistants.store = store.clone();
            ws.assistants.notes.memory = memory.clone();
        })
    });
    found_agents(cx, &ws, &["claude"]);
    no_projects(cx, &ws);
    changed(cx, &ws);
    Run { handle, ws, _holds: vec![Box::new(clock), Box::new(guard), Box::new(drafts), Box::new(link), Box::new(no_path)] }
}

/// What the engine told its Thread since the last time it was heard, told to the pane `pane` as the pipe of a real Thread carries it, and the window is let look.
fn carry(cx: &mut TestAppContext, run: &Run, pane: PaneId, adapter: &Rig, heard: &mut usize) {
    let events: Vec<Event> = adapter.events[*heard..].to_vec();
    *heard = adapter.events.len();
    let terminal = cx.update(|cx| run.ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&events, cx)));
    cx.run_until_parked();
}

/// The person types `words` in the Thread of `pane` and sends them: the messages that the Thread handed to its adapter, which is what the stand-in pane keeps of them.
fn said_in(cx: &mut TestAppContext, run: &Run, pane: PaneId, words: &str) -> Vec<String> {
    let at = run.ws.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.root.leaves().contains(&pane))).expect("the Thread has its tab");
    with(cx, run.handle, &run.ws, move |ws, window, cx| ws.select_tab_at(at, window, cx));
    settle(cx, run.handle);
    let chat = cx.update(|cx| {
        let ws = run.ws.read(cx);
        let chat = ws.panes[&pane].chat.clone().expect("the Thread's view");
        let store = ws.assistants.store.clone();
        chat.update(cx, |chat, _| chat.use_assistant_store(store));
        chat
    });
    ChatView::forget_told();
    cx.update_window(run.handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(words, window, cx))).expect("the window is open");
    cx.run_until_parked();
    cx.update_window(run.handle, |_, window, cx| chat.update(cx, |chat, cx| chat.send_written(window, cx))).expect("the window is open");
    cx.run_until_parked();
    settle(cx, run.handle);
    settle(cx, run.handle);
    ChatView::said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// The rows of the Thread in `pane`, as its window keeps them.
fn items_in(cx: &mut TestAppContext, run: &Run, pane: PaneId) -> Vec<Item> {
    cx.update(|cx| run.ws.read(cx).panes[&pane].terminal.read(cx).chat().map(|log| log.items.clone()).unwrap_or_default())
}

/// Which tab of the page of the helper the Thread in `pane` shows, and whether the person has gone on into the conversation.
fn page_of(cx: &mut TestAppContext, run: &Run, pane: PaneId) -> PageView {
    let chat = cx.update(|cx| run.ws.read(cx).panes[&pane].chat.clone()).expect("the pane shows a Thread");
    cx.update(|cx| chat.read(cx).space_view())
}

/// The tie of the helper `id` to the conversation `session`, as the file of the helpers keeps it.
fn binding_of(store: &Store, id: &AssistantId, session: &str) -> BindingId {
    let kept = store.read();
    let one = kept.get(id).expect("the helper is kept");
    one.bindings.iter().find(|binding| binding.is_active() && binding.conversation.as_deref() == Some(session)).map(|binding| binding.id.clone()).expect("tied to that conversation")
}

/// What the decisions of the helper in its folder of its own come to for the conversation of `binding`: how many of them it would still be told, and how many it was told already.
fn still_to_tell(store: &Store, memory: &Memory, id: &AssistantId, project: &ProjectId, binding: &BindingId) -> (usize, usize) {
    let using = Use { assistant: id, project, host: "", agent: "claude", account: "", key: binding.as_str(), binding: None };
    let words = memory.read().context(&store.read(), &using);
    (words.items.len(), words.already)
}

/// The words of the text blocks of a `session/prompt` request, one under the other: what the agent was given.
fn prompt_words(request: &Value) -> String {
    let blocks = request["params"]["prompt"].as_array().cloned().unwrap_or_default();
    blocks.iter().filter(|block| block["type"] == "text").filter_map(|block| block["text"].as_str()).collect::<Vec<_>>().join("\n")
}

/// The stand-in agent's answer to `initialize`: what Claude Code's adapter says of itself, cut to what a Thread reads, with `capabilities` of the session.
fn agent_up(capabilities: Value) -> Step {
    let result = json!({"protocolVersion": 1, "agentInfo": {"name": "stand-in", "title": "Claude Code", "version": "1"}, "agentCapabilities": capabilities, "authMethods": []});
    Step::Reply { method: "initialize".into(), nth: 0, body: json!({"jsonrpc": "2.0", "id": 0, "result": result}) }
}

/// The stand-in agent's answer to the request `method` that the engine made, which is `result`.
fn agent_answers(method: &str, result: Value) -> Step {
    Step::Reply { method: method.into(), nth: 0, body: json!({"jsonrpc": "2.0", "id": 0, "result": result}) }
}

/// What the stand-in agent tells of its session: `what` is the update.
fn agent_tells(what: Value) -> Step {
    Step::Agent(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": SESSION, "update": what}}))
}

#[gpui_kit::test]
fn a_helper_made_with_no_project_keeps_its_id_its_conversation_and_its_one_result_from_its_first_message_to_a_window_opened_again(cx: &mut TestAppContext) {
    // The files of the journey: the helpers, and what its person decided for them. Both windows are started over them.
    let file = place("own-journey");
    let decisions = crate::testkit::scratch::fresh("own-journey-memory");
    let kept = || Memory::at(crate::assistant_memory::file::place_in(&decisions)).with_clock(|| 1_000);

    let (id, home, binding, on_the_wire) = {
        let store = store_at(&file);
        let memory = kept();
        let run = started(cx, "first", FIRST, &store, &memory);

        // No Project: the person makes Ada by the sheet, and her Thread opens in a folder of her own, on the page that every helper's Thread opens on.
        with(cx, run.handle, &run.ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
        type_name(cx, run.handle, &run.ws, "Ada");
        press_save(cx, run.handle, &run.ws);
        let (id, roots) = the_one_named(&store, "Ada");
        assert!(roots.len() == 1 && is_home(&roots[0]), "allowed in a folder of its own alone: {roots:?}");
        let home = roots[0].clone();
        let pane = run.ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("her Thread is in front");
        assert_ne!(pane, FIRST, "a Thread of her own");
        let project = store.read().get(&id).map(|one| one.allowed[0].project.clone()).expect("allowed in her folder");
        settle(cx, run.handle);
        settle(cx, run.handle);
        assert_eq!(page_of(cx, &run, pane), PageView { tab: PageTab::Overview, away: false }, "her Thread opens on her page, at its Overview");
        is_called_its_own_folder(cx, run.handle, &run.ws, &id, pane, "just made");

        // The person kept a rule for her. Her adapter starts, opens a conversation and says which it is, and the window ties her to it.
        keep(&store, &memory, &id, &project, RULE);
        let mut adapter = Rig::in_folder(VendorId::Claude, None, std::path::PathBuf::from(&home));
        adapter.play(&agent_up(json!({"loadSession": true})));
        adapter.play(&agent_answers("session/new", json!({"sessionId": SESSION})));
        let mut heard = 0;
        carry(cx, &run, pane, &adapter, &mut heard);
        changed(cx, &run.ws);
        let binding = binding_of(&store, &id, SESSION);
        assert_eq!(still_to_tell(&store, &memory, &id, &project, &binding), (1, 0), "nothing was told to this conversation yet");

        // The first message: the person writes it on her page, the Thread hands it to the adapter with the rule in front of the words, and the page gives way to the conversation.
        let first = said_in(cx, &run, pane, ASK);
        assert_eq!(first.len(), 1, "one message went: {first:?}");
        assert!(first[0].contains("ten lines"), "the rule that was kept goes with the first message: {first:?}");
        assert_eq!(crate::acp::after_the_note(&first[0]), Some(ASK), "and the person's own words follow it");
        assert_eq!(page_of(cx, &run, pane), PageView { tab: PageTab::Overview, away: true }, "the page gave way to her conversation");
        // A queued message alone is not evidence that the conversation received the note.
        assert_eq!(still_to_tell(&store, &memory, &id, &project, &binding), (1, 0));

        // The adapter is given what the Thread said, as its pipe carries it, and the stand-in agent answers and ends its turn.
        adapter.play(&Step::Say(first[0].clone()));
        let asked = adapter.sent("session/prompt");
        assert_eq!(asked.len(), 1, "the agent was asked once: {asked:?}");
        let on_the_wire = prompt_words(&asked[0]);
        assert!(on_the_wire.contains("ten lines") && on_the_wire.contains(ASK), "what the agent was given holds the rule and the words: {on_the_wire}");
        // This stand-in does not echo the user row. Acknowledge only after inspecting its actual prompt.
        cx.update(|cx| {
            let terminal = run.ws.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.sends_mut().confirm_standing_for_test();
                cx.notify();
            });
        });
        cx.run_until_parked();
        settle(cx, run.handle);
        settle(cx, run.handle);
        assert_eq!(still_to_tell(&store, &memory, &id, &project, &binding), (0, 1), "the message took the rule: it is marked as told to this conversation");
        adapter.play(&agent_tells(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": ANSWER}})));
        adapter.play(&agent_answers("session/prompt", json!({"stopReason": "end_turn"})));
        adapter.play(&Step::Wait(15.0));
        assert!(adapter.left_out.is_empty(), "the stand-in agent said nothing that the engine could not meet: {:?}", adapter.left_out);
        carry(cx, &run, pane, &adapter, &mut heard);
        settle(cx, run.handle);
        settle(cx, run.handle);

        // The result: one answer in her Thread, and the turn ended well.
        let items = items_in(cx, &run, pane);
        let answers: Vec<&str> = items.iter().filter_map(|item| if let Item::Said(text) = item { Some(text.as_str()) } else { None }).collect();
        assert!(answers.len() == 1 && answers[0].contains(ANSWER), "the result stands once in her Thread: {items:?}");
        assert!(items.iter().any(|item| matches!(item, Item::Footer { how: How::Fine, .. })), "and the turn ended well: {items:?}");
        is_called_its_own_folder(cx, run.handle, &run.ws, &id, pane, "after her first answer");
        (id, home, binding, on_the_wire)
    };

    // Cursio is closed and opened again: a new window over the same files, and a new adapter, which goes back to the conversation and is told it again by its agent.
    let store = store_at(&file);
    let memory = kept();
    let run = started(cx, "again", AGAIN, &store, &memory);
    assert_eq!(the_one_named(&store, "Ada"), (id.clone(), vec![home.clone()]), "the same helper, by the same id, in the same folder of its own");
    assert_eq!(binding_of(&store, &id, SESSION), binding, "tied to the same conversation, by the same tie");
    let act = run.ws.read_with(cx, |ws, cx| ws.assistant_act(id.as_str(), cx));
    let Act::Resume { past, .. } = act else { panic!("a press on her goes back to her conversation") };
    assert_eq!(past.id, SESSION, "the conversation that she was tied to, and no new one");
    let said = with(cx, run.handle, &run.ws, |ws, window, cx| ws.talk_to_assistant(id.as_str(), window, cx));
    assert!(matches!(said, Said::Opened), "her Thread opens");
    let pane = run.ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("her Thread is in front");
    assert_ne!(pane, AGAIN, "a Thread of her own");

    let mut adapter = Rig::in_folder(VendorId::Claude, Some(SESSION.to_string()), std::path::PathBuf::from(&home));
    adapter.play(&agent_up(json!({"loadSession": true})));
    adapter.play(&agent_tells(json!({"sessionUpdate": "user_message_chunk", "messageId": "m1", "content": {"type": "text", "text": on_the_wire}})));
    adapter.play(&agent_tells(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": ANSWER}})));
    adapter.play(&agent_answers("session/load", json!({})));
    adapter.play(&Step::Wait(15.0));
    assert!(adapter.left_out.is_empty(), "the stand-in agent said nothing that the engine could not meet: {:?}", adapter.left_out);
    let mut heard = 0;
    carry(cx, &run, pane, &adapter, &mut heard);
    changed(cx, &run.ws);
    settle(cx, run.handle);
    settle(cx, run.handle);

    // The conversation is what she had: her message once and her result once, told by the session and not put again, and no second conversation was tied for it.
    let items = items_in(cx, &run, pane);
    let asked: Vec<&str> = items.iter().filter_map(|item| if let Item::User { text, .. } = item { Some(text.as_str()) } else { None }).collect();
    assert!(asked.len() == 1 && asked[0].contains(ASK), "the person's message stands once: {items:?}");
    let answers: Vec<&str> = items.iter().filter_map(|item| if let Item::Said(text) = item { Some(text.as_str()) } else { None }).collect();
    assert!(answers.len() == 1 && answers[0].contains(ANSWER), "the result stands once: {items:?}");
    assert_eq!(binding_of(&store, &id, SESSION), binding, "still the one tie");
    let ties = store.read().get(&id).map(|one| one.bindings.iter().filter(|binding| binding.is_active()).count());
    assert_eq!(ties, Some(1), "and no other conversation was tied to her");

    // What the first message told is not told again: the rule is marked for that tie, which is the one that the Thread is of now.
    let project = store.read().get(&id).map(|one| one.allowed[0].project.clone()).expect("allowed in her folder");
    assert_eq!(still_to_tell(&store, &memory, &id, &project, &binding), (0, 1), "the rule that the first message took is still marked as told to it");
    let made = run.ws.read_with(cx, |ws, cx| ws.standing_of(pane, cx)).expect("her Thread is a helper's");
    assert!(made.told.is_none(), "and her Thread has no rule to tell again");

    // Her page lists that one conversation by its tie, and her folder is called what it is, in the window that was opened again.
    let space = run.ws.read_with(cx, |ws, cx| ws.space_of(pane, true, cx)).and_then(|given| given.space).expect("her Thread has a page");
    assert_eq!((space.name.as_str(), space.assistant.as_str()), ("Ada", id.as_str()), "it is her page");
    assert_eq!(space.chats.iter().map(|chat| chat.binding.clone()).collect::<Vec<_>>(), vec![binding.as_str().to_string()], "with her one conversation on it");
    is_called_its_own_folder(cx, run.handle, &run.ws, &id, pane, "after the window was opened again");
}
