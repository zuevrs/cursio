//! A list that is not drawn does not hold the keyboard (fix140, the window monkey, seed 1010).
//!
//! `FocusChanges` (⌥⌘C, "Show what changed") puts the keyboard on the changes list of the right panel. The list is drawn only when git has
//! been read; in a folder that is no repository, where git is not installed, while it is still being asked or where it failed, the panel
//! says one sentence in its place. A handle that no element holds is no keyboard at all: the window had no key context, every shortcut
//! of it was dead, and only a click gave the keys back.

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
