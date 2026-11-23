//! `Close window` (b3536): Control-Command-W closes the window whole, as its red button does, whatever the window holds, and the palette's row does the same.
//! Rex Beta's `client.window.close` and Cursor's `closeWindow` are on Shift-Command-W, which is Close tab's here (the tab goes and the window stays), so the window has
//! a key of its own and Close tab keeps its keys. The shell is GPUI's test platform over a session that is closed, with the app's own keys, through the real input path
//! (as in `settings_toggle_tests`).

use super::settings_toggle_tests::{Opened, opened, press};
use crate::palette::Command;
use gpui_kit::TestAppContext;

/// How many windows the app has: the shell's, until the key takes it away.
fn windows(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| cx.windows().len())
}

/// The tabs that the window has, as its workspace counts them.
fn tabs(cx: &mut TestAppContext, o: &Opened) -> usize {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    local.read_with(cx, |workspace, _| workspace.tabs.len())
}

#[gpui_kit::test]
fn control_command_w_closes_the_window_that_has_a_tab_in_it(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert_eq!(tabs(cx, &o), 1, "the window starts with one tab");
    assert_eq!(windows(cx), 1, "the window is up");
    // Nothing is drawn after the press: a window that is gone has no frame to draw.
    cx.simulate_keystrokes(o.handle, "ctrl-cmd-w");
    cx.run_until_parked();
    assert_eq!(windows(cx), 0, "the key closes the window, with its tab in it");
}

#[gpui_kit::test]
fn shift_command_w_still_closes_the_tab_only(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert_eq!(tabs(cx, &o), 1);
    press(cx, &o, "cmd-shift-w");
    assert_eq!(tabs(cx, &o), 0, "Close tab takes the tab");
    assert_eq!(windows(cx), 1, "and leaves the window, as it did before the window had a key of its own");
}

#[gpui_kit::test]
fn the_palette_row_close_window_closes_the_window_as_the_key_does(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert_eq!(windows(cx), 1, "the window is up");
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| local.update(cx, |workspace, cx| workspace.run_command(Command::CloseWindow, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(windows(cx), 0, "the row hands the shell the same action as the key, and the window goes");
}
