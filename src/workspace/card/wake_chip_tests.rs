//! What the Running list of the Sessions panel says of how a helper wakes its Manager (`Session::wake_mode_of`): nothing for the usual, a quiet word under the
//! name of the helper's row for the others (and never on the Manager's own), and the three lines of the helper's menu with the one that stands marked.

use super::family_rows::{second_words, wake_words, WAKE_LINES};
use super::session_flat_tests::panel_at_work;
use super::*;
use crate::wire::WakeMode;
use crate::workspace::popover_kit::{drawn, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A Manager at work (the pane 1) and the helper that it started (the pane 2), as two rows of the Running list.
fn family(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let opened = panel_at_work(cx, &[("Lead", "Claude Code"), ("Helper", "Codex")], Vec::new());
    cx.update(|cx| opened.2.read(cx).session.set_parent_for_test(2, Some(1)));
    opened.2.update(cx, |_, cx| cx.notify());
    opened
}

fn say(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, mode: WakeMode) {
    cx.update(|cx| view.read(cx).session.set_wake_for_test(pane, mode));
    view.update(cx, |_, cx| cx.notify());
}

#[test]
fn the_words_say_nothing_for_the_usual_and_name_the_manager_for_the_others() {
    assert_eq!(wake_words(WakeMode::End), None);
    assert_eq!(wake_words(WakeMode::Stuck), Some("Manager: if stuck"));
    assert_eq!(wake_words(WakeMode::Off), Some("Manager: never"));
    // The lines of the menu: one for each mode, in the order of the words of the command line, each known by a key of its own.
    let modes: Vec<WakeMode> = WAKE_LINES.iter().map(|line| line.2).collect();
    assert_eq!(modes, [WakeMode::End, WakeMode::Stuck, WakeMode::Off]);
    let keys: Vec<&str> = WAKE_LINES.iter().map(|line| line.1).collect();
    assert_eq!(keys, ["wake-end", "wake-stuck", "wake-off"]);
    assert!(WAKE_LINES.iter().all(|line| line.0.starts_with("Tell the Manager: ")), "{WAKE_LINES:?}");
}

#[test]
fn the_line_under_a_helper_has_how_it_wakes_its_manager_first_so_that_a_narrow_panel_cuts_the_other_words() {
    assert_eq!(second_words(WakeMode::End, None), None, "the usual says nothing and a row with nothing to say has no second line");
    assert_eq!(second_words(WakeMode::End, Some("via builder".into())).as_deref(), Some("via builder"), "and leaves the line that was there as it was");
    assert_eq!(second_words(WakeMode::Stuck, None).as_deref(), Some("Manager: if stuck"));
    assert_eq!(second_words(WakeMode::Off, Some("Writing src/lib.rs".into())).as_deref(), Some("Manager: never \u{b7} Writing src/lib.rs"));
}

#[gpui_kit::test]
fn a_helper_that_wakes_its_manager_at_every_end_has_no_word_on_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = family(cx);
    assert!(drawn(cx, handle, "session-running-").iter().any(|name| name == "session-running-1"), "the helper's row is in the list");
    assert!(drawn(cx, handle, "session-wake-chip-").is_empty(), "the usual is not said");
}

#[gpui_kit::test]
fn a_helper_that_is_told_only_when_stuck_or_never_says_so_under_its_name_and_its_manager_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = family(cx);
    say(cx, &view, 2, WakeMode::Stuck);
    // The Manager has a word of its own too, as a pane the server said it of; it began nobody's helper row, so it has no chip.
    say(cx, &view, 1, WakeMode::Off);
    let at = |cx: &mut TestAppContext| spots(cx, handle, "session-wake-chip-");
    let stuck = at(cx);
    assert_eq!(stuck.keys().map(String::as_str).collect::<Vec<_>>(), ["session-wake-chip-1"], "{stuck:?}");
    let row = spots(cx, handle, "session-running-").remove("session-running-1").expect("the helper's row");
    let chip = stuck["session-wake-chip-1"];
    assert!(chip[0] >= row[0] && chip[0] + chip[2] <= row[0] + row[2] + 0.5, "the words stand inside the row and never past its end: {chip:?} in {row:?}");
    assert!(chip[1] >= row[1] + 14.0 && chip[1] + chip[3] <= row[1] + row[3] + 0.5, "under the name, on the second line of the row: {chip:?} in {row:?}");
    // Mended to the new fact (b3719): the box of a session's row is its pitch less the point of room that stands under it.
    assert!((row[3] + calm::ROW_SPACE - calm::session_row_height()).abs() < 0.5, "and the row is as tall as every row: {row:?}");
    say(cx, &view, 2, WakeMode::Off);
    assert_eq!(at(cx).len(), 1, "never is said too");
    say(cx, &view, 2, WakeMode::End);
    assert!(at(cx).is_empty(), "and the word goes when the helper is told at every end again");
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
    assert_eq!(
        lines,
        ["family-menu-end", "family-menu-move-to-window", "family-menu-open", "family-menu-parent", "family-menu-wake-end", "family-menu-wake-off", "family-menu-wake-stuck"],
        "the helper can be opened, taken out into a window, its parent opened, told how to wake its Manager, and ended"
    );
    // The Manager began no pane of its own: no parent to open, and nobody to tell.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_family_menu(1, at(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    let lines = drawn(cx, handle, "family-menu-");
    assert!(lines.iter().all(|name| !name.contains("wake")), "{lines:?}");
}
