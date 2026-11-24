//! The way `terminal.alt_click_moves_cursor` (b3631) reaches the panes of a window: a pane that is open takes the setting when it moves, with no restart, and a pane that is made after it has the
//! setting from its first frame. What a pane does with a click is in `view/alt_click_window_tests.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;

/// Whether an Option-click in the pane moves the cursor of its line.
fn moves(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&pane].view.read(cx).alt_click_moves_cursor)
}

fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>, text: &str) {
    let config = Config::parse(text).expect("a file that the config reads");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config, cx)));
}

#[gpui_kit::test]
fn the_setting_reaches_the_panes_that_are_open_and_the_pane_that_is_made_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[81, 82], "two", window, cx);
        ws
    });
    assert!(moves(cx, &workspace, 81) && moves(cx, &workspace, 82), "a window whose file says nothing has the click move the cursor");
    say(cx, &workspace, "[terminal]\nalt_click_moves_cursor = false\n");
    assert!(!moves(cx, &workspace, 81) && !moves(cx, &workspace, 82), "every pane that was open stops at once when the setting moves");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| tab_of(ws, &[83], "later", window, cx))).expect("the window is open");
    assert!(!moves(cx, &workspace, 83), "a pane that is made after the setting has it from its first frame");
    say(cx, &workspace, "[terminal]\nalt_click_moves_cursor = true\n");
    assert!(moves(cx, &workspace, 81) && moves(cx, &workspace, 82) && moves(cx, &workspace, 83), "and all of them move the cursor again when it is turned on");
}
