//! What the window does for a path that was asked for from outside it (`Workspace::open_from_outside` and `go_to_pane`, build84, c2 to c4):
//! a folder opens as a tab, the Terminal that nobody used goes with it, a file is shown, and what cannot be done is said in words. A window
//! of GPUI's test platform holds a workspace whose panes are stand-ins (nothing is spawned).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::open_door::Said;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// Where the shell of the first pane says it stands. `Home` is the home folder that the WINDOW has: it is read once the window is open, because the guard of a window test gives the window a
/// home of its own (`probe::lock_window`, b644) and a `procinfo::home()` read before the window opens is the Mac's, which the window never sees.
enum Cwd {
    Is(Option<PathBuf>),
    Home,
}

impl From<Option<PathBuf>> for Cwd {
    fn from(cwd: Option<PathBuf>) -> Cwd {
        Cwd::Is(cwd)
    }
}

/// A folder of its own in the temp folder with no git in it, called `Notes`. The folder that holds it is the one to remove (`gone`).
fn a_folder(name: &str) -> PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let notes = base.join(format!("cursio-open-outside-{}-{name}", std::process::id())).join("Notes");
    std::fs::create_dir_all(&notes).expect("a folder");
    notes
}

fn gone(notes: &Path) {
    let _ = std::fs::remove_dir_all(notes.parent().expect("a folder that holds it"));
}

/// A window with `tabs` tabs of one pane each (panes 40, 41 ...), the first in front, whose Terminal is a shell in `cwd`. `machine` says
/// that the window shows a Computer.
fn scene(cx: &mut TestAppContext, roots: &Path, cwd: impl Into<Cwd>, tabs: usize, machine: Option<&str>) -> Scene {
    let roots = roots.display().to_string();
    let machine = machine.map(str::to_string);
    let cwd = cwd.into();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.project_roots = vec![roots];
        // What the Mac the test runs on remembers of its own projects (`state.json`) is not what the test is about.
        ws.projects.recents = projects::Recents::new(&[]);
        for n in 0..tabs {
            tab_of(&mut ws, &[40 + n as PaneId], "tab", window, cx);
        }
        ws.active = 0;
        let terminal = ws.panes[&40].terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.process = Some("zsh".to_string());
            terminal.cwd = match cwd {
                Cwd::Is(cwd) => cwd,
                Cwd::Home => crate::procinfo::home(),
            };
            terminal.exited = None;
            terminal.lost = false;
        });
        ws.machine = machine;
        ws
    })
}

fn asked(cx: &mut TestAppContext, scene: &Scene, path: &Path) -> Said {
    let (_, handle, workspace) = scene;
    handle
        .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_from_outside(path, window, cx)))
        .expect("the window is open")
}

fn went(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Said {
    let (_, handle, workspace) = scene;
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.go_to_pane(pane, window, cx))).expect("the window is open")
}

/// The folder of the pane in front, and how many tabs there are.
fn front(scene: &Scene, cx: &mut TestAppContext) -> (Option<PathBuf>, usize) {
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        (ws.panes[&ws.tabs[ws.active].focused].terminal.read(cx).cwd.clone(), ws.tabs.len())
    })
}

#[gpui_kit::test]
fn a_folder_asked_for_from_outside_opens_as_a_tab_in_front_and_a_used_terminal_stays(cx: &mut TestAppContext) {
    let notes = a_folder("opens");
    let elsewhere = notes.parent().expect("a parent").to_path_buf();
    let scene = scene(cx, &elsewhere, Some(elsewhere.clone()), 1, None);
    assert_eq!(asked(cx, &scene, &notes), Said::Opened);
    assert_eq!(front(&scene, cx), (Some(notes.clone()), 2), "the folder is a new tab, in front; the Terminal that was used stays");
    gone(&notes);
}

#[gpui_kit::test]
fn the_terminal_that_nobody_used_goes_with_the_folder_that_started_the_app(cx: &mut TestAppContext) {
    let notes = a_folder("first");
    let scene = scene(cx, notes.parent().expect("a parent"), Cwd::Home, 1, None);
    assert_eq!(asked(cx, &scene, &notes), Said::Opened);
    assert_eq!(front(&scene, cx), (Some(notes.clone()), 1), "the folder is the only tab");
    gone(&notes);
}

#[gpui_kit::test]
fn a_folder_that_is_not_there_or_not_a_folder_is_refused_in_words_and_opens_nothing(cx: &mut TestAppContext) {
    let notes = a_folder("refused");
    let scene = scene(cx, notes.parent().expect("a parent"), None, 1, None);
    let home = crate::procinfo::home();
    let missing = notes.join("not-here");
    let shown = projects::shown(&missing, home.as_deref());
    assert_eq!(asked(cx, &scene, &missing), Said::Refused(format!("{shown}: it is not there")));
    assert_eq!(front(&scene, cx).1, 1);
    gone(&notes);
}

#[gpui_kit::test]
fn a_file_is_shown_in_the_viewer_and_no_tab_is_opened(cx: &mut TestAppContext) {
    let notes = a_folder("file");
    let file = notes.join("todo.md");
    std::fs::write(&file, "# todo\n").expect("a file");
    let scene = scene(cx, notes.parent().expect("a parent"), None, 1, None);
    assert_eq!(asked(cx, &scene, &file), Said::Shown);
    let subject = cx.update(|cx| scene.2.read(cx).preview_subject());
    assert_eq!(subject.map(|(path, _)| path), Some(file));
    assert_eq!(front(&scene, cx).1, 1);
    gone(&notes);
}

#[gpui_kit::test]
fn the_window_of_a_computer_does_not_open_a_path_of_this_mac(cx: &mut TestAppContext) {
    let notes = a_folder("computer");
    let scene = scene(cx, notes.parent().expect("a parent"), None, 1, Some("devbox"));
    let said = asked(cx, &scene, &notes);
    assert!(matches!(&said, Said::Refused(words) if words.contains("another Computer")), "{said:?}");
    assert_eq!(front(&scene, cx).1, 1);
    gone(&notes);
}

#[gpui_kit::test]
fn the_tab_that_has_a_pane_comes_to_the_front_and_a_pane_that_is_not_known_yet_is_not_yet(cx: &mut TestAppContext) {
    let scene = scene(cx, Path::new("/tmp"), None, 3, None);
    assert_eq!(went(cx, &scene, 42), Said::Went);
    assert_eq!(cx.update(|cx| scene.2.read(cx).active), 2);
    assert_eq!(went(cx, &scene, 40), Said::Went);
    assert_eq!(cx.update(|cx| scene.2.read(cx).active), 0);
    assert_eq!(went(cx, &scene, 99), Said::NotYet);
    assert_eq!(cx.update(|cx| scene.2.read(cx).active), 0, "a pane that is not known leaves the window where it is");
}
