//! The window-level tests of Open Folder...: what the answer of the dialog does (a new tab in the folder, the folder remembered as a
//! project, or one plain line when it cannot be opened), the project list of `⌘O` that holds the folder beside the repositories and
//! has the way to open another as its first row, and the button of that list when it has no project in it. A window of GPUI's test
//! platform holds a workspace whose pane is a stand-in (a closed session: nothing is spawned); the dialog is the platform's queue of
//! path prompts, which a test answers as a person would (`simulate_path_prompt_response`), so the whole way from the press to the tab
//! is the one the window takes.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{self, window};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the window said to nobody in particular (`Tell`) while a test ran.
type Told = Rc<RefCell<Vec<String>>>;

/// A folder of its own in the temp folder with no git in it, called `Notes`: the folder of a person who keeps notes. The folder that
/// holds it is the one to remove (`gone`).
fn a_folder(name: &str) -> PathBuf {
    // The temp folder of a Mac is a link (`/var` is `/private/var`): the folder is told as the system tells it, as a dialog would.
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let notes = base.join(format!("cursio-open-folder-{}-{name}", std::process::id())).join("Notes");
    std::fs::create_dir_all(&notes).expect("a folder");
    notes
}

/// What `a_folder` made, taken away again.
fn gone(notes: &Path) {
    let _ = std::fs::remove_dir_all(notes.parent().expect("a folder that holds it"));
}

/// A window with one tab, in a folder that is nobody's project, whose config looks for repositories in `roots` and nowhere else (the
/// scan of the window would otherwise read the folders of the Mac the test runs on).
fn scene(cx: &mut TestAppContext, roots: &Path) -> (Scene, Told) {
    let roots = roots.display().to_string();
    let scene = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.project_roots = vec![roots];
        // What the Mac the test runs on remembers of its own projects (`state.json`) is not what the test is about: nothing is yet.
        ws.projects.recents = projects::Recents::new(&[]);
        tab_of(&mut ws, &[40], "work", window, cx);
        ws.active = 0;
        ws
    });
    let told: Told = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&scene.2, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    (scene, told)
}

/// Runs `run` on the workspace of the scene, in its window.
fn with<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    workspace: &Entity<Workspace>,
    run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> R {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
}

/// The folder and the project of the pane in front.
fn front_of(ws: &Workspace, cx: &gpui_kit::App) -> (Option<PathBuf>, Option<(PathBuf, projects::Kind)>) {
    let pane = &ws.panes[&ws.tabs[ws.active].focused];
    (pane.terminal.read(cx).cwd.clone(), pane.project.as_ref().map(|found| (found.root.clone(), found.kind)))
}

/// The rows of the list of projects as the window says them: their titles, the first row first.
fn rows_of(text: &str) -> Vec<String> {
    let list = &text[text.find("palette: projects").expect("the list of projects is open")..];
    list.lines().skip(1).filter_map(|line| line.get(4..)).map(str::to_string).collect()
}

#[gpui_kit::test]
fn a_folder_with_no_git_that_was_opened_is_a_new_tab_in_it_and_a_project_that_is_remembered(cx: &mut TestAppContext) {
    let notes = a_folder("opened");
    let ((_guard, handle, workspace), told) = scene(cx, notes.parent().expect("a parent"));
    with(cx, handle, &workspace, |ws, window, cx| {
        assert!(ws.projects.recents.list().is_empty(), "nothing is a project before it is opened");
        ws.open_folder_chosen(notes.clone(), window, cx);
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(ws.tabs.len(), 2, "a new tab opens, and the one that was there stays");
        assert_eq!(front_of(ws, cx), (Some(notes.clone()), Some((notes.clone(), projects::Kind::Folder))), "the tab is in the folder, a project of its own");
        assert_eq!(ws.projects.recents.list(), std::slice::from_ref(&notes), "and it is kept with the projects that were worked in");
        // The menu of the strip's chip lists it by its name, as it lists a repository. Mended by `build311_horizontal_project_chip` (his A912a, rule 8): the strip has the one chip, the
        // scope's, and the old chip that named the project of the pane in front is not drawn there (`bar: projects chip: none`).
        assert!(ws.scope_facts(cx).listed.iter().any(|listed| listed.root == notes && listed.name == "Notes"), "{:?}", ws.scope_facts(cx));
        assert!(ws.describe(cx).contains("bar: projects chip: none\n"), "{}", ws.describe(cx));
        // What is inside it is in it, the nearest being the folder itself.
        let inside = notes.join("daily");
        std::fs::create_dir_all(&inside).expect("a subfolder");
        let found = ws.find_project(&inside, None).expect("what is in an opened folder is in the project");
        assert_eq!((found.root, found.kind), (notes.clone(), projects::Kind::Folder));
        // A neighbour nobody opened is no project, and a plain cd into it is not a way to make it one.
        assert_eq!(ws.find_project(&notes.parent().expect("a parent").join("Elsewhere"), None), None);
    });
    // When the pane moves into a subfolder of the remembered non-git project, the Files panel keeps the project root (`Notes`)
    // rather than re-rooting at `Notes/daily`, matching the top-bar chip and the left panel.
    with(cx, handle, &workspace, |ws, _window, cx| {
        ws.files.open = true;
        let focused = ws.tabs[ws.active].focused;
        let pane = ws.panes.get(&focused).expect("focused pane").terminal.clone();
        pane.update(cx, |terminal, _cx| {
            terminal.cwd = Some(notes.join("daily"));
        });
        ws.follow_projects(cx);
        ws.follow_files(cx);
        assert_eq!(
            ws.files.tree.as_ref().map(files::Tree::root),
            Some(notes.as_path()),
            "the Files panel stays rooted at the remembered folder when the pane moves into a subfolder"
        );
    });
    assert!(told.borrow().is_empty(), "a folder that opens says nothing: {:?}", told.borrow());
    gone(&notes);
}

#[gpui_kit::test]
fn a_folder_that_is_gone_or_is_not_a_folder_says_so_in_one_line_and_opens_nothing(cx: &mut TestAppContext) {
    let notes = a_folder("trouble");
    let ((_guard, handle, workspace), told) = scene(cx, notes.parent().expect("a parent"));
    let (vanished, file) = (notes.join("not-there"), notes.join("a-file.txt"));
    std::fs::write(&file, "text").expect("a file");
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.open_folder_chosen(vanished.clone(), window, cx);
        ws.open_folder_chosen(file.clone(), window, cx);
        assert_eq!(ws.tabs.len(), 1, "no tab opens for either");
        assert!(ws.projects.recents.list().is_empty(), "and neither is remembered");
    });
    let said = told.borrow().clone();
    assert_eq!(said.len(), 2, "one line for each: {said:?}");
    assert!(said[0].ends_with("not-there is not there any more."), "{said:?}");
    assert!(said[1].ends_with("a-file.txt is not a folder."), "{said:?}");
    gone(&notes);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_folder_that_cannot_be_read_says_so_in_one_line_and_opens_nothing(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let notes = a_folder("locked");
    let ((_guard, handle, workspace), told) = scene(cx, notes.parent().expect("a parent"));
    let locked = notes.join("private");
    std::fs::create_dir(&locked).expect("a folder");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).expect("permissions");
    // A person who may read everything (root) cannot make this folder unreadable: there is nothing to look at then.
    if std::fs::read_dir(&locked).is_err() {
        with(cx, handle, &workspace, |ws, window, cx| {
            ws.open_folder_chosen(locked.clone(), window, cx);
            assert_eq!(ws.tabs.len(), 1, "no tab opens");
            assert!(ws.projects.recents.list().is_empty(), "and nothing is remembered");
        });
        let said = told.borrow().clone();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].ends_with("private cannot be read."), "{said:?}");
    }
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).expect("permissions");
    gone(&notes);
}

#[gpui_kit::test]
fn the_project_list_has_the_opened_folder_by_its_name_and_the_way_to_open_another_as_its_first_row(cx: &mut TestAppContext) {
    let notes = a_folder("listed");
    let ((_guard, handle, workspace), _told) = scene(cx, notes.parent().expect("a parent"));
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.open_folder_chosen(notes.clone(), window, cx);
        ws.open_projects(window, cx);
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        // The palette's commands are in sentence case since `fix5_shell_polish` (S3-8): the row says `Open folder...`.
        assert_eq!(rows_of(&ws.describe(cx)), ["Open folder...", "Notes"], "{}", ws.describe(cx));
        // The folder says `Folder` where a repository would say its branch, and that a tab is in it.
        let listed = ws.project_entries(cx);
        let (entry, open) = listed.iter().find(|(entry, _)| entry.title == "Notes").expect("the folder is listed");
        assert!(*open, "a tab is in it");
        let detail = entry.detail.clone().unwrap_or_default();
        assert!(detail.contains("\u{b7} Folder"), "{detail}");
        assert!(!detail.contains("git") && !detail.contains("repo"), "a folder with no git does not say git: {detail}");
    });
    // The first row is found by typing what it does, and stays first of what that finds.
    with(cx, handle, &workspace, |ws, window, cx| {
        let palette = ws.palette.clone().expect("the list is open");
        palette.update(cx, |palette, cx| palette.type_text("open", window, cx));
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(rows_of(&ws.describe(cx)).first().map(String::as_str), Some("Open folder..."), "{}", ws.describe(cx));
    });
    gone(&notes);
}

#[gpui_kit::test]
fn the_project_list_with_no_project_says_what_one_is_once_and_has_a_button_that_opens_a_folder(cx: &mut TestAppContext) {
    let notes = a_folder("button");
    let ((_guard, handle, workspace), _told) = scene(cx, notes.parent().expect("a parent"));
    // The tab of the scene is in no project, and nothing was opened: the list is empty.
    with(cx, handle, &workspace, |ws, window, cx| ws.open_projects(window, cx));
    let text = cx.update(|cx| workspace.read(cx).describe(cx));
    assert!(text.contains("  nothing: No project yet\n"), "{text}");
    assert!(text.contains("  hint: A folder you opened, or a folder with a git repository.\n"), "{text}");
    assert!(text.contains("  button: Open folder\u{2026}\n"), "{text}");
    assert!(!text.contains("Open folder..."), "the button stands in the place of the row: {text}");
    // The button is drawn, and a press on it asks the system for a folder, one, and no file.
    assert!(popover_kit::drawn(cx, handle, "palette-").contains(&"palette-open-folder".to_string()));
    assert!(!cx.did_prompt_for_paths());
    popover_kit::click(cx, handle, "palette-", "palette-open-folder");
    assert!(cx.did_prompt_for_paths(), "the dialog was asked for");
    let chosen = notes.clone();
    cx.simulate_path_prompt_response(move |options| {
        assert!(options.directories && !options.files && !options.multiple, "a folder, one: {options:?}");
        Some(vec![chosen])
    });
    cx.run_until_parked();
    // What was chosen is a tab in it, and the list went away.
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(ws.tabs.len(), 2);
        assert_eq!(front_of(ws, cx), (Some(notes.clone()), Some((notes.clone(), projects::Kind::Folder))));
        assert!(ws.palette.is_none(), "the list closed");
    });
    gone(&notes);
}

#[gpui_kit::test]
fn a_dialog_that_is_cancelled_opens_nothing(cx: &mut TestAppContext) {
    let notes = a_folder("cancelled");
    let ((_guard, handle, workspace), told) = scene(cx, notes.parent().expect("a parent"));
    with(cx, handle, &workspace, |ws, window, cx| ws.open_folder(window, cx));
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(ws.tabs.len(), 1, "no tab opens");
        assert!(ws.projects.recents.list().is_empty(), "nothing is remembered");
    });
    assert!(told.borrow().is_empty(), "a cancel says nothing: {:?}", told.borrow());
    gone(&notes);
}
