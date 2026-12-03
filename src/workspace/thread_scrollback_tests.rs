//! The scrollback of the pane of a Thread: a pane that the window makes for a Thread keeps at most `THREAD_SCROLLBACK` lines, a Terminal the number that the
//! settings say. A window of GPUI's test platform holds a workspace whose panes are stand-ins (a closed session: nothing is spawned).

use super::door_tests::{quiet_workspace, tab_of};
use super::panes::{scrollback_for, THREAD_SCROLLBACK};
use super::popover_kit::window;
use crate::testkit::steps::with;
use gpui_kit::TestAppContext;

/// A Thread of a stand-in agent, as the window starts one (never a real agent).
const THREAD: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp";

#[test]
fn a_thread_keeps_two_thousand_lines_at_the_most_and_a_lower_setting_stays_as_it_is() {
    assert_eq!(THREAD_SCROLLBACK, 2_000);
    assert_eq!(scrollback_for(10_000, true), 2_000, "the default of ten thousand lines");
    assert_eq!(scrollback_for(100_000, true), 2_000, "the most that the settings take");
    assert_eq!(scrollback_for(500, true), 500, "a person who asked for less has less");
    assert_eq!(scrollback_for(0, true), 0, "and none is none");
    assert_eq!(scrollback_for(10_000, false), 10_000, "a Terminal is what the settings say");
    assert_eq!(scrollback_for(100_000, false), 100_000);
}

#[gpui_kit::test]
fn the_pane_that_the_window_makes_for_a_thread_has_two_thousand_lines_and_a_shell_the_ten_thousand_of_the_settings(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[60], "front", window, cx);
        ws.active = 0;
        ws
    });
    let (setting, thread, shell) = with(cx, handle, &workspace, |ws, window, cx| {
        let thread = ws.spawn_pane(None, Some(THREAD.to_string()), window, cx);
        let shell = ws.spawn_pane(None, Some("ls".to_string()), window, cx);
        (ws.config.terminal.scrollback, ws.panes[&thread].terminal.read(cx).scrollback_lines(), ws.panes[&shell].terminal.read(cx).scrollback_lines())
    });
    assert_eq!(setting, 10_000, "the settings of a window that nobody changed");
    assert_eq!(thread, 2_000, "the Thread's own terminal is not where it is read");
    assert_eq!(shell, 10_000, "a Terminal is what the settings say");
}
