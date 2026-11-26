//! How a helper wakes its Manager (`Session::wake_mode_of`): the three lines of the helper's menu. The quiet word that the helper's row of the Running list of the Sessions panel had under
//! its name, the second line it was cut from, and the tests that read them are gone with the panel (his A1089a, rule 8: the rows at work have no place in the list's group `Earlier`).

use super::family_rows::WAKE_LINES;
use super::session_flat_tests::panel_at_work;
use super::*;
use crate::wire::WakeMode;
use crate::workspace::popover_kit::drawn;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A Manager at work (the pane 1) and the helper that it started (the pane 2).
fn family(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let opened = panel_at_work(cx, &[("Lead", "Claude Code"), ("Helper", "Codex")], Vec::new());
    cx.update(|cx| opened.2.read(cx).session.set_parent_for_test(2, Some(1)));
    opened.2.update(cx, |_, cx| cx.notify());
    opened
}

#[test]
fn the_lines_of_the_menu_are_one_for_each_mode_in_the_order_of_the_words_of_the_command_line() {
    let modes: Vec<WakeMode> = WAKE_LINES.iter().map(|line| line.2).collect();
    assert_eq!(modes, [WakeMode::End, WakeMode::Stuck, WakeMode::Off]);
    let keys: Vec<&str> = WAKE_LINES.iter().map(|line| line.1).collect();
    assert_eq!(keys, ["wake-end", "wake-stuck", "wake-off"]);
    assert!(WAKE_LINES.iter().all(|line| line.0.starts_with("Tell the Manager: ")), "{WAKE_LINES:?}");
}

#[gpui_kit::test]
fn the_menu_of_a_helper_has_the_three_lines_and_the_menu_of_a_manager_that_began_nobody_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = family(cx);
    let at = || gpui_kit::point(gpui_kit::px(120.0), gpui_kit::px(160.0));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_family_menu(2, at(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    let lines = drawn(cx, handle, "family-menu-");
    // Mended to the new fact (Move to window): the menu of an agent that runs in this window has the line that takes it out into a window of its own (`agent_window.rs`), so the list has one
    // more name; the other lines are as they were.
    // Mended to the new fact (the door Beside, b1692): a helper that has a tab of its own has the line that brings it beside its Manager, so the list has one more name again.
    assert_eq!(
        lines,
        ["family-menu-beside", "family-menu-end", "family-menu-move-to-window", "family-menu-open", "family-menu-parent", "family-menu-wake-end", "family-menu-wake-off", "family-menu-wake-stuck"],
        "the helper can be brought beside its Manager, opened, taken out into a window, its parent opened, told how to wake its Manager, and ended"
    );
    // The Manager began no pane of its own: no parent to open, and nobody to tell.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_family_menu(1, at(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    let lines = drawn(cx, handle, "family-menu-");
    assert!(lines.iter().all(|name| !name.contains("wake")), "{lines:?}");
}
