//! The way `terminal.smooth_resize` (b3500) reaches the panes of a window: a pane that is open takes the setting when it moves, with no restart, and a pane that is made after it has the setting
//! from its first frame. What a pane does with it (holds a size back until it has stood still) is in `terminal_smooth_resize_tests.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;

/// Whether the pane holds a size back until it has stood still.
fn holds(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).smooth_resize())
}

fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>, text: &str) {
    let config = Config::parse(text).expect("a file that the config reads");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config, cx)));
}

#[gpui_kit::test]
fn the_setting_reaches_the_panes_that_are_open_and_the_pane_that_is_made_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[71, 72], "two", window, cx);
        ws
    });
    assert!(!holds(cx, &workspace, 71) && !holds(cx, &workspace, 72), "a window whose file says nothing tells its programs every size, as it always did");
    say(cx, &workspace, "[terminal]\nsmooth_resize = true\n");
    assert!(holds(cx, &workspace, 71) && holds(cx, &workspace, 72), "every pane that was open holds a size back from the moment the setting moves");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| tab_of(ws, &[73], "later", window, cx))).expect("the window is open");
    assert!(holds(cx, &workspace, 73), "a pane that is made after the setting has it from its first frame");
    say(cx, &workspace, "[terminal]\nsmooth_resize = false\n");
    assert!(!holds(cx, &workspace, 71) && !holds(cx, &workspace, 72) && !holds(cx, &workspace, 73), "and all of them let it go when it is turned off");
}
