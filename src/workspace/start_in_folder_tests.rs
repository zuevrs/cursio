//! The first run's Start (`Workspace::start_in_folder`): the folder is opened as a tab as Open Folder opens one, and the Terminal in the
//! home folder that stood under the card goes with it if nothing was done in it. A tab that was used stays, and so does the Terminal when
//! the folder cannot be opened. A window of GPUI's test platform holds a workspace whose panes are stand-ins (nothing is spawned).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the window said to nobody in particular (`Tell`) while a test ran.
pub(super) type Told = Rc<RefCell<Vec<String>>>;

/// Where the shell of the first pane says it stands. `Home` is the home folder that the WINDOW has: it is read once the window is open, because the guard of a window test gives the window a
/// home of its own (`probe::lock_window`, b644) and a `procinfo::home()` read before the window opens is the Mac's, which the window never sees.
pub(super) enum Cwd {
    Is(Option<PathBuf>),
    Home,
}

/// A folder of its own in the temp folder with no git in it, called `Notes`. The folder that holds it is the one to remove (`gone`).
pub(super) fn a_folder(name: &str) -> PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let notes = base.join(format!("cursio-start-in-folder-{}-{name}", std::process::id())).join("Notes");
    std::fs::create_dir_all(&notes).expect("a folder");
    notes
}

pub(super) fn gone(notes: &Path) {
    let _ = std::fs::remove_dir_all(notes.parent().expect("a folder that holds it"));
}

/// A window with the first tab of a run (pane 40) and `more` tabs after it, whose Terminal is as the shell and the folder say: the
/// plain Terminal that opening Cursio makes is a shell in the home folder.
pub(super) fn scene(cx: &mut TestAppContext, roots: &Path, process: Option<&str>, cwd: Cwd, more: usize) -> (Scene, Told) {
    let roots = roots.display().to_string();
    let process = process.map(str::to_string);
    let scene = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.project_roots = vec![roots];
        // What the Mac the test runs on remembers of its own projects (`state.json`) is not what the test is about.
        ws.projects.recents = projects::Recents::new(&[]);
        tab_of(&mut ws, &[40], "first", window, cx);
        for n in 0..more {
            tab_of(&mut ws, &[41 + n as PaneId], "other", window, cx);
        }
        ws.active = 0;
        let terminal = ws.panes[&40].terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.process = process;
            terminal.cwd = match cwd {
                Cwd::Is(cwd) => cwd,
                Cwd::Home => crate::procinfo::home(),
            };
            terminal.exited = None;
            terminal.lost = false;
        });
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

fn start(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, folder: &Path) {
    handle
        .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.start_in_folder(folder.to_path_buf(), window, cx)))
        .expect("the window is open");
}

/// The folder of the pane in front.
fn front(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> Option<PathBuf> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes[&ws.tabs[ws.active].focused].terminal.read(cx).cwd.clone()
    })
}

pub(super) fn tabs(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| workspace.read(cx).tabs.len())
}

#[gpui_kit::test]
fn start_opens_the_folder_and_the_terminal_in_the_home_folder_that_nobody_used_goes(cx: &mut TestAppContext) {
    let notes = a_folder("goes");
    // A shell that has said nothing yet of where it is stands as well as one that says it is in the home folder.
    for (name, cwd) in [("said", Cwd::Home), ("silent", Cwd::Is(None))] {
        let ((_guard, handle, workspace), told) = scene(cx, notes.parent().expect("a parent"), Some("zsh"), cwd, 0);
        start(cx, handle, &workspace, &notes);
        assert_eq!(tabs(&workspace, cx), 1, "{name}: the folder is the only tab, and the Terminal in the home folder is gone");
        assert_eq!(front(&workspace, cx), Some(notes.clone()), "{name}");
        assert!(told.borrow().is_empty(), "{name}: {:?}", told.borrow());
    }
    gone(&notes);
}

#[gpui_kit::test]
fn a_first_tab_that_was_used_stays_when_the_folder_opens(cx: &mut TestAppContext) {
    let notes = a_folder("stays");
    let elsewhere = notes.parent().expect("a parent").to_path_buf();
    let cases: [(&str, Option<&str>, Cwd, usize); 4] = [
        ("a program is running in it", Some("claude"), Cwd::Home, 0),
        ("the shell was taken to another folder", Some("zsh"), Cwd::Is(Some(elsewhere)), 0),
        ("it is not the only tab", Some("zsh"), Cwd::Home, 1),
        ("a program is in front and the folder is not said", Some("vim"), Cwd::Is(None), 0),
    ];
    for (what, process, cwd, more) in cases {
        let ((_guard, handle, workspace), _told) = scene(cx, notes.parent().expect("a parent"), process, cwd, more);
        start(cx, handle, &workspace, &notes);
        assert_eq!(tabs(&workspace, cx), more + 2, "{what}: the tab stays and the folder is a new one");
        assert_eq!(front(&workspace, cx), Some(notes.clone()), "{what}: the folder is in front");
    }
    gone(&notes);
}

#[gpui_kit::test]
fn a_folder_that_cannot_be_opened_leaves_the_terminal_and_says_so_in_one_line(cx: &mut TestAppContext) {
    let notes = a_folder("missing");
    let missing = notes.join("not-here");
    let ((_guard, handle, workspace), told) = scene(cx, notes.parent().expect("a parent"), Some("zsh"), Cwd::Home, 0);
    start(cx, handle, &workspace, &missing);
    assert_eq!(tabs(&workspace, cx), 1, "nothing opened, so nothing goes: a person is never left with no tab");
    let told = told.borrow().clone();
    assert!(matches!(told.as_slice(), [one] if one.ends_with("is not there any more.")), "{told:?}");
    gone(&notes);
}

#[gpui_kit::test]
fn a_folder_with_a_space_brackets_and_cyrillic_letters_in_its_name_opens_as_it_was_given_and_the_terminal_that_nobody_used_goes(cx: &mut TestAppContext) {
    // A user folder and a project folder as a person on Windows has them, in a folder of the test's own that is taken away whole.
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let outer = base.join(format!("cursio-start-in-folder-{}-odd", std::process::id()));
    let folder = outer.join("Иван Петров").join("Мой проект (2)").join("app 1");
    std::fs::create_dir_all(&folder).expect("a folder");
    let ((_guard, handle, workspace), told) = scene(cx, folder.parent().expect("a parent"), Some("zsh"), Cwd::Home, 0);
    start(cx, handle, &workspace, &folder);
    assert_eq!(tabs(&workspace, cx), 1, "the folder is the only tab, and the Terminal in the home folder is gone");
    assert_eq!(front(&workspace, cx), Some(folder.clone()), "the folder is the one that was given, byte for byte");
    assert!(told.borrow().is_empty(), "{:?}", told.borrow());
    let _ = std::fs::remove_dir_all(&outer);
}
