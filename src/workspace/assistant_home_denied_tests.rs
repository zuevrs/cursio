//! A helper whose folder of its own cannot be made (`assistants::sheet::settle_home`): after `Create & open` with no Project, after a change of the helper to none, and after a press on a helper that is
//! allowed nowhere where the window lists no Project. What the person is told is why the folder was not made, and never that a Project is missing; the sheet stays with what was typed; and the next
//! press goes on with the SAME helper, so that none is made twice and no Project that nobody named is allowed in its place. A real window of GPUI's test platform with stand-in panes and the assistants
//! in a file of the test's own; no agent is started (`NoProgramsOnPath`). The folder is refused by a FILE that stands where the folders of its own are made, and the file goes when the test mends the matter.

use super::assistants_tests::{changed, counts, found_agents, project_folder, scene, with};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistants::id::AssistantId;
use crate::assistants::record::Draft;
use crate::assistants::store::{Store, is_home};
use crate::open_door::Said;
use crate::projects::Recents;
use crate::testkit::assistants::{of_project, personal};
use gpui_kit::{AnyWindowHandle, TestAppContext};

// A number that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const TAB: PaneId = 9797;

/// The place where the folders of its own are made: two folders above the one of any assistant.
fn homes_of(store: &Store) -> PathBuf {
    let any = AssistantId::parse(&format!("asst-{}", "1".repeat(32))).expect("the shape of an id");
    store.home_of(&any, "x").parent().and_then(|one| one.parent()).expect("two folders deep").to_path_buf()
}

/// A file stands where the folders of its own are made: no folder can be made below it.
fn refuse(store: &Store) {
    let homes = homes_of(store);
    std::fs::create_dir_all(homes.parent().expect("a folder above it")).expect("the folder of the file of the assistants");
    std::fs::write(homes, b"in the way").expect("a file in the way");
}

/// The file goes: the folders can be made again.
fn mend(store: &Store) {
    std::fs::remove_file(homes_of(store)).expect("the file goes");
}

/// What the system says of the folder of the assistant `id`, called `name`, as the window words it. Asked while the folder is refused: where it is not, this makes the folder.
fn why_of(store: &Store, id: &AssistantId, name: &str) -> String {
    let home = store.home_of(id, name);
    crate::io_words::why_at(&home, &crate::atomic_file::make_private_folders(&home).expect_err("the folder cannot be made"))
}

/// Words typed in the name of the sheet.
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

/// What the sheet holds now, where it is open: what it says went wrong, and the name that is typed in it.
fn sheet_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(Option<String>, String)> {
    ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| (sheet.fault.clone(), sheet.fields.name.clone())))
}

/// The helpers of this name that are in use, each with the folders that it is allowed in.
fn made(store: &Store, name: &str) -> Vec<(AssistantId, Vec<String>)> {
    store.read().active().filter(|one| one.name == name).map(|one| (one.id.clone(), one.allowed.iter().map(|allowed| allowed.root.clone()).collect())).collect()
}

/// What the pane says in its corner, where it says anything.
fn note_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| ws.read(cx).panes[&pane].note.as_ref().map(|note| note.text.clone()))
}

#[gpui_kit::test]
fn a_helper_made_with_no_project_whose_folder_cannot_be_made_says_why_keeps_the_sheet_and_is_saved_again_as_the_same_one(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "denied-new", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[])));
    let before = counts(cx, &ws);

    // `Create & open` with a name and no Project, where the folders of its own cannot be made.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    type_name(cx, handle, &ws, "Mira");
    refuse(&store);
    press_save(cx, handle, &ws);

    let kept = made(&store, "Mira");
    assert_eq!(kept.len(), 1, "the helper is made: {kept:?}");
    let (id, roots) = kept[0].clone();
    assert!(roots.is_empty(), "it is allowed nowhere: no folder was made and no Project was put in its place: {roots:?}");
    let why = why_of(&store, &id, "Mira");
    let (fault, typed) = sheet_of(cx, &ws).expect("the sheet stays, with what was typed");
    assert_eq!(typed, "Mira");
    assert!(fault.as_deref().is_some_and(|words| words.contains(&why)), "it says why the folder was not made: {fault:?} ({why})");
    assert_eq!(counts(cx, &ws), before, "and nothing opened");

    // Pressed again while the folder still cannot be made: the same helper and the same reason, and no second helper.
    press_save(cx, handle, &ws);
    assert_eq!(made(&store, "Mira"), kept, "the second press made no second helper and allowed nothing");
    let (fault, _) = sheet_of(cx, &ws).expect("the sheet stays");
    assert!(fault.as_deref().is_some_and(|words| words.contains(&why)), "it says the reason of the folder again, and not that the name is taken: {fault:?}");

    // The folder can be made: the same press goes on with the same helper, and its Thread opens.
    mend(&store);
    press_save(cx, handle, &ws);
    assert!(sheet_of(cx, &ws).is_none(), "the sheet goes");
    let kept = made(&store, "Mira");
    assert_eq!(kept.len(), 1, "one helper: {kept:?}");
    assert_eq!(kept[0].0, id, "the one that the first press made");
    assert!(kept[0].1.len() == 1 && is_home(&kept[0].1[0]), "allowed in its folder of its own alone: {:?}", kept[0].1);
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and its Thread is open");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(id), "in front, and it is Mira's own");
}

#[gpui_kit::test]
fn a_change_of_a_helper_to_no_project_whose_folder_cannot_be_made_is_not_called_changed_and_is_saved_again_as_the_same_one(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "denied-edit", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[])));
    let root = project_folder("denied-edit");
    let wren = store.create(Draft { allowed: of_project("Wren", &root.to_string_lossy()).allowed, ..personal("Wren") }).expect("made");
    changed(cx, &ws);
    let before = counts(cx, &ws);
    let said_changed = tr_f!("{name} is changed", name = "Wren");

    // The sheet that changes it takes its Project back and leaves none, where the folders of its own cannot be made.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(wren.clone()), window, cx));
    with(cx, handle, &ws, |ws, _, _| ws.assistants.sheet.as_mut().expect("the sheet is open").fields.folders.clear());
    refuse(&store);
    press_save(cx, handle, &ws);

    assert!(made(&store, "Wren")[0].1.is_empty(), "the Project is taken back, which was written, and no folder or Project stands in its place");
    let why = why_of(&store, &wren, "Wren");
    let (fault, _) = sheet_of(cx, &ws).expect("the sheet stays");
    assert!(fault.as_deref().is_some_and(|words| words.contains(&why)), "it says why the folder was not made: {fault:?} ({why})");
    assert_ne!(note_of(cx, &ws, TAB).as_deref(), Some(said_changed.as_str()), "and it is not said to be changed");

    // Pressed again while the folder still cannot be made: the reason of the folder, and not that it was changed somewhere else meanwhile.
    press_save(cx, handle, &ws);
    let (fault, _) = sheet_of(cx, &ws).expect("the sheet stays");
    assert!(fault.as_deref().is_some_and(|words| words.contains(&why)), "{fault:?}");

    // The folder can be made: the same press goes on with the same helper.
    mend(&store);
    press_save(cx, handle, &ws);
    assert!(sheet_of(cx, &ws).is_none(), "the sheet goes");
    let kept = made(&store, "Wren");
    assert_eq!(kept.len(), 1, "one helper: {kept:?}");
    assert_eq!(kept[0].0, wren, "the same one");
    assert!(kept[0].1.len() == 1 && is_home(&kept[0].1[0]), "allowed in its folder of its own alone, and not in the Project that was taken back: {:?}", kept[0].1);
    assert_eq!(note_of(cx, &ws, TAB).as_deref(), Some(said_changed.as_str()), "and now it is said to be changed");
    assert_eq!(counts(cx, &ws), before, "a change opens no Thread");
}

#[gpui_kit::test]
fn a_press_on_a_helper_allowed_nowhere_whose_folder_cannot_be_made_says_why_and_not_that_a_project_is_missing_and_the_next_press_goes_on(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "denied-press", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[])));
    let ines = store.create(personal("Ines")).expect("made");
    changed(cx, &ws);
    let before = counts(cx, &ws);
    refuse(&store);
    let why = why_of(&store, &ines, "Ines");

    let said = with(cx, handle, &ws, |ws, window, cx| ws.talk_to_assistant(ines.as_str(), window, cx));
    let Said::Refused(words) = said else { panic!("a press that cannot open it is refused") };
    assert!(words.contains(&why), "it says why the folder was not made: {words}");
    assert!(!words.contains(&tr!("No Project yet: open a folder first").to_string()), "and it does not ask for a Project, for none is what is wrong: {words}");
    assert_eq!(counts(cx, &ws), before, "nothing opened");
    assert!(made(&store, "Ines")[0].1.is_empty(), "and nothing was allowed to it");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.allow.is_none()), "and no card asks which Project");

    // The folder can be made: the next press is the retry, of the same helper.
    mend(&store);
    let said = with(cx, handle, &ws, |ws, window, cx| ws.talk_to_assistant(ines.as_str(), window, cx));
    assert!(matches!(said, Said::Opened), "its Thread opens");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "one Thread, in one tab");
    let kept = made(&store, "Ines");
    assert_eq!(kept.len(), 1, "one helper: {kept:?}");
    assert_eq!(kept[0].0, ines, "the same one");
    assert!(kept[0].1.len() == 1 && is_home(&kept[0].1[0]), "allowed in its folder of its own alone: {:?}", kept[0].1);
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(ines), "in front");
}
