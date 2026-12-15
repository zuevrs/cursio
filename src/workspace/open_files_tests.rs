//! The files that are open in the window are told to each Thread in it, for the `@` list (`open_files.rs`): the file that is looked at, while it is, and none when the panel puts it away.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::Event;
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const PANE: PaneId = 93;

/// A folder of the test's own with a file in it, which goes when the test does.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("cursio-open-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder of the test's own");
        std::fs::write(dir.join("a.rs"), "fn a() {}\n").expect("a file");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A window with one tab whose pane tells a conversation (nothing runs in it): the pane is a Thread, which the window made as it does when the program speaks (`chat_changed`).
fn a_window_with_a_thread(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "open-files", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    let terminal = cx.update(|cx| workspace.read(cx).panes[&PANE].terminal.clone());
    terminal.update(cx, |terminal, cx| {
        terminal.hears(&[Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w/open".into(), ready: true, session: None }], cx);
        cx.notify();
    });
    cx.run_until_parked();
    (guard, handle, workspace)
}

/// What the Thread of the pane was told is open.
fn told(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Vec<PathBuf>> {
    cx.update(|cx| workspace.read(cx).panes[&PANE].chat.as_ref().map(|chat| chat.read(cx).open_files().to_vec()))
}

#[gpui_kit::test]
fn the_thread_is_told_which_file_is_open_when_one_is_opened_and_none_when_it_is_put_away(cx: &mut TestAppContext) {
    let scratch = Scratch::new("told");
    let file = scratch.0.join("a.rs");
    let (_guard, handle, workspace) = a_window_with_a_thread(cx);
    assert_eq!(told(cx, &workspace), Some(Vec::new()), "the pane is a Thread, and no file is open");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.files.tree = Some(crate::files::Tree::far(scratch.0.clone()))));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.preview_open(&file, window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(cx.update(|cx| workspace.read(cx).open_file_paths()), std::slice::from_ref(&file), "the window says that the file that is looked at is open");
    assert_eq!(told(cx, &workspace), Some(vec![file]), "and the Thread was told, by the frame that followed");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.preview_close(window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(told(cx, &workspace), Some(Vec::new()), "a file that is put away is no longer open, and the Thread is told so");
}
