//! Cmd-W when there is nothing left to close. Rex Beta's `client.close` "closes the tab or window when there is no pane", and Cursor's Cmd-W closes the window when no
//! editor is open: the key closes the pane, the last pane takes its tab with it, and in the window with no tab it closes the window as the red button does, after
//! the settings window and any sheet that stands over the window have been put away by their own press of the key. The shell is GPUI's test platform over a session that is closed, with the
//! app's own keys, through the real input path (as in `settings_toggle_tests`).

use super::settings_toggle_tests::{opened, press, settings_open, settle, Opened};
use gpui_kit::TestAppContext;

/// How many windows the app has: the shell's, until a press of Cmd-W takes it away.
fn windows(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| cx.windows().len())
}

/// The shell's window with its one tab closed, the way the window closes it: the window that stays up with no tab.
fn emptied(cx: &mut TestAppContext) -> Opened {
    let o = opened(cx);
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| local.update(cx, |workspace, cx| workspace.close_tab_at(0, window, cx))).expect("the window is open");
    settle(cx, &o);
    assert!(local.read_with(cx, |workspace, _| workspace.is_empty_window()), "the window has no tab now");
    o
}

/// A press of Cmd-W that may take the window with it: nothing is drawn after it (a window that is gone has no frame to draw).
fn press_and_let_the_window_go(cx: &mut TestAppContext, o: &Opened) {
    cx.simulate_keystrokes(o.handle, "cmd-w");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn cmd_w_in_the_window_with_no_tab_closes_the_window(cx: &mut TestAppContext) {
    let o = emptied(cx);
    assert_eq!(windows(cx), 1, "the window is up");
    press_and_let_the_window_go(cx, &o);
    assert_eq!(windows(cx), 0, "Cmd-W with nothing open closes the window");
}

#[gpui_kit::test]
fn the_last_tab_goes_with_the_first_cmd_w_and_the_window_with_the_next(cx: &mut TestAppContext) {
    let o = opened(cx);
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    assert_eq!(local.read_with(cx, |workspace, _| workspace.tabs.len()), 1, "the window starts with one tab");
    press(cx, &o, "cmd-w");
    assert!(local.read_with(cx, |workspace, _| workspace.is_empty_window()), "the first Cmd-W closed the pane and its tab");
    assert_eq!(windows(cx), 1, "and left the window");
    press_and_let_the_window_go(cx, &o);
    assert_eq!(windows(cx), 0, "the next one closes the window");
}

#[gpui_kit::test]
fn the_settings_window_of_a_window_with_no_tab_is_put_away_before_the_window_goes(cx: &mut TestAppContext) {
    let o = emptied(cx);
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o), "the settings are open in their window");
    assert_eq!(windows(cx), 2, "which is a second window");
    press(cx, &o, "cmd-w");
    assert!(!settings_open(cx, &o), "the first Cmd-W, pressed in it, puts the settings away");
    assert_eq!(windows(cx), 1, "and leaves the window");
    press_and_let_the_window_go(cx, &o);
    assert_eq!(windows(cx), 0, "the next one closes it");
}
