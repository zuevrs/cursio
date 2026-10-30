//! A list that is not drawn does not hold the keyboard (fix140, the window monkey, seed 1010).
//!
//! `FocusChanges` (⌥⌘C, "Show what changed") puts the keyboard on the changes list of the right panel. The list is drawn only when git has
//! been read; in a folder that is no repository, where git is not installed or where it failed with nothing read, the panel says one
//! sentence in its place. A handle that no element holds is no keyboard at all: the window had no key context, every shortcut of it was
//! dead, and only a click gave the keys back. While git is still being asked the list is on its way, and the key takes its handle at once
//! (r130: the first mend took the keyboard back to the pane in that state too, and `keys_panels_gui.sh` caught it).

use super::*;
use crate::gitops;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The window of one pane whose folder is not a repository: git said so, and the panel has a sentence where the list would be.
fn window_of_a_folder_without_git(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let dir = std::env::temp_dir().join(format!("cursio-changes-keyboard-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
        }
        ws.files.following = Some(dir.clone());
        ws.files.tree = Some(files::Tree::new(dir));
        ws.files.card.ship.trouble = Some(gitops::Error::NotARepo);
        ws.files.card.ship.read = None;
        ws.files.card.ship.reading = None;
        ws.focus_current(window, cx);
        ws
    })
}

#[gpui_kit::test]
fn show_what_changed_in_a_folder_with_no_repository_leaves_the_keyboard_in_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of_a_folder_without_git(cx);
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-c", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let (panel_shows_changes, pane_has_keyboard, contexts) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            (
                ws.files.open && ws.files.card.view == card::View::Changes,
                ws.panes.get(&1).unwrap().view.read(cx).focus.is_focused(window),
                window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" "),
            )
        })
        .unwrap();
    assert!(panel_shows_changes, "the panel opens on the changes, as the key says");
    assert!(pane_has_keyboard, "there is no list to walk, so the keyboard stays with the pane");
    assert!(contexts.contains("Workspace"), "and the keys of the window still have a place to go to: {contexts:?}");
}

/// What `card_changes` draws, as the keyboard has to know it: the list is held where git has been read and while it is still being asked, and a
/// sentence that stays (no folder, no repository, no git, a failure with nothing read) holds none.
#[gpui_kit::test]
fn the_changes_list_counts_as_drawn_while_git_is_asked_and_not_where_a_sentence_stays(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = window_of_a_folder_without_git(cx);
    let failed = || Some(gitops::Error::Failed { code: Some(1), output: "boom".into() });
    let mut drawn = |tree: bool, trouble: Option<gitops::Error>, read: bool| {
        view.update(cx, |ws, _| {
            let root = std::env::temp_dir().join(format!("cursio-changes-keyboard-{}", std::process::id()));
            ws.files.tree = tree.then(|| files::Tree::new(root.clone()));
            ws.files.card.ship.trouble = trouble;
            ws.files.card.ship.read = read.then(|| ship::Read {
                root,
                status: gitops::Status {
                    branch: gitops::Branch { name: Some("main".to_string()), oid: None, upstream: None, ahead: 0, behind: 0 },
                    files: Vec::new(),
                    more: 0,
                },
                branch_changes: None,
                at: std::time::Instant::now(),
                of: Vec::new(),
                settled: Vec::new(),
            });
            ws.changes_list_is_drawn()
        })
    };
    assert!(!drawn(false, None, false), "no folder: one sentence says to open one");
    assert!(!drawn(true, Some(gitops::Error::NotARepo), false), "not a repository: one sentence says so");
    assert!(!drawn(true, Some(gitops::Error::NotARepo), true), "not a repository, whatever was read before: `card_changes` returns the sentence first");
    assert!(!drawn(true, Some(gitops::Error::NoGit), false), "no git on the computer: one sentence says so");
    assert!(!drawn(true, failed(), false), "git failed and nothing was read: the sentence with the button to try again");
    assert!(drawn(true, failed(), true), "git failed after an earlier read: the list of that read is still drawn");
    assert!(drawn(true, None, false), "git is still being asked: the list is on its way and the key takes its handle now (keys_panels_gui.sh)");
    assert!(drawn(true, None, true), "git has been read: the list is drawn");
}
