//! `Archive older sessions` in the menu of an earlier row, through the real input path: it puts every row under that one away in ONE press, with ONE line that says how many and
//! ONE Undo, and Command-Z takes the whole run back with one press. Which rows it takes is with its code (`session_bulk`); these say that the menu offers the line where a row is
//! under the one it was opened on, and that the window does what it says.

use super::session_archive_tests::{key, mark_of, panel, past, point_at, settle};
use super::session_keys_tests::press_key;
use super::*;
use crate::workspace::notice::UNDO_LINE;
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// Time goes by: the clock of the window's motion and the executor's, where the timers of the window are.
fn wait(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// Five sessions of one agent, newest first. Each test names its own, for the marks file of a test run is one for the whole process.
pub(super) fn five(prefix: &str) -> Vec<sessions::Past> {
    (0..5).map(|at| past(&format!("{prefix}-{at}"), &format!("Session {prefix} {at}"), 30 + 60 * at)).collect()
}

pub(super) fn is_away(cx: &mut TestAppContext, view: &Entity<Workspace>, session: &sessions::Past) -> bool {
    mark_of(cx, view, session).is_some_and(|mark| mark.hidden)
}

/// What the line over the panes says: nothing when none is up.
pub(super) fn the_line(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).notice_report())
}

/// The menu of the row at `ix` opened with the pointer on it and a press of its dots, and the names of its lines.
fn menu_of(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> Vec<String> {
    point_at(cx, handle, &format!("session-earlier-{ix}"));
    click(cx, handle, "session-", &format!("session-menu-{ix}"));
    cx.executor().run_until_parked();
    drawn(cx, handle, "session-menu-")
}

/// Command-Z where the keyboard is in a window at work: in the pane in front, which has it unless a person has gone into a field or a list.
fn press_z(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    cx.run_until_parked();
    press_key(cx, handle, "cmd-z");
}

#[gpui_kit::test]
fn the_menu_of_an_earlier_row_has_archive_older_sessions_only_where_a_row_is_under_it(cx: &mut TestAppContext) {
    let list = five("older-a");
    let (_guard, handle, _view) = panel(cx, 244.0, list);
    settle(cx, handle);
    let lines = menu_of(cx, handle, 1);
    assert!(lines.iter().any(|name| name == "session-menu-archive-older"), "three rows are under the second one: {lines:?}");
    // It stands with the line that archives the row itself, and above the lines that copy.
    let at = spots(cx, handle, "session-menu-");
    let (hide, older, copy) = (at["session-menu-hide"], at["session-menu-archive-older"], at["session-menu-copy-id"]);
    assert!(hide[1] < older[1] && older[1] < copy[1], "under Archive and over the copies: {hide:?} {older:?} {copy:?}");
    drop(_guard);

    // The last row has nothing under it, and its menu has no such line.
    let (_guard, handle, _view) = panel(cx, 244.0, five("older-b"));
    settle(cx, handle);
    let lines = menu_of(cx, handle, 4);
    assert!(lines.iter().any(|name| name == "session-menu-hide"), "the menu is open: {lines:?}");
    assert!(!lines.iter().any(|name| name == "session-menu-archive-older"), "no row is under the last one: {lines:?}");
}

#[gpui_kit::test]
fn a_pinned_row_and_a_list_of_one_have_no_archive_older_line(cx: &mut TestAppContext) {
    let list = five("older-c");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_session_pin(&key(&list[2]), cx)));
    settle(cx, handle);
    // The pinned one stands first, above the others: it has no age in the order, so nothing is "older" than it.
    let lines = menu_of(cx, handle, 0);
    assert!(lines.iter().any(|name| name == "session-menu-hide") && !lines.iter().any(|name| name == "session-menu-archive-older"), "{lines:?}");
    drop(_guard);

    let (_guard, handle, _view) = panel(cx, 244.0, vec![past("older-d-0", "Only one", 5)]);
    settle(cx, handle);
    let lines = menu_of(cx, handle, 0);
    assert!(lines.iter().any(|name| name == "session-menu-hide") && !lines.iter().any(|name| name == "session-menu-archive-older"), "{lines:?}");
}

#[gpui_kit::test]
fn archive_older_sessions_puts_every_row_under_it_away_with_one_line_and_one_undo(cx: &mut TestAppContext) {
    let list = five("older-e");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    menu_of(cx, handle, 1);
    click(cx, handle, "session-menu-", "session-menu-archive-older");
    cx.executor().run_until_parked();
    let away: Vec<bool> = list.iter().map(|session| is_away(cx, &view, session)).collect();
    assert_eq!(away, [false, false, true, true, true], "the two rows at the top stay, the three under the second are put away");
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0", "session-earlier-1"], "and they have left the list");
    // ONE line that says how many, with ONE button.
    let line = the_line(cx, &view);
    assert!(line.contains("3 sessions"), "the line says how many: {line:?}");
    assert_eq!(spots(cx, handle, "session-archive-undo").len(), 1, "one Undo for the three");
    click(cx, handle, "session-archive-undo", "session-archive-undo");
    for session in &list {
        assert!(mark_of(cx, &view, session).is_none(), "the Undo put {} back as it was, with no mark left", session.id);
    }
    assert_eq!(the_line(cx, &view), "", "and the line is over");
}

#[gpui_kit::test]
fn command_z_takes_the_whole_run_back_with_one_press_after_the_line_has_gone(cx: &mut TestAppContext) {
    let list = five("older-f");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    menu_of(cx, handle, 0);
    click(cx, handle, "session-menu-", "session-menu-archive-older");
    cx.executor().run_until_parked();
    assert!((1..5).all(|at| is_away(cx, &view, &list[at])), "four rows are put away");
    wait(cx, UNDO_LINE + Duration::from_millis(500));
    assert_eq!(the_line(cx, &view), "", "the line is gone");
    press_z(cx, handle, &view);
    assert!((0..5).all(|at| mark_of(cx, &view, &list[at]).is_none()), "one Command-Z took all four back");
    press_z(cx, handle, &view);
    assert!((0..5).all(|at| mark_of(cx, &view, &list[at]).is_none()), "a second press has nothing to take back");
}

#[gpui_kit::test]
fn what_the_hand_took_out_of_the_fold_is_left_alone_by_the_undo_of_the_run(cx: &mut TestAppContext) {
    let list = five("older-g");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    menu_of(cx, handle, 0);
    click(cx, handle, "session-menu-", "session-menu-archive-older");
    cx.executor().run_until_parked();
    // One of the four is taken out of the fold by hand, and pinned; then the Undo of the run comes: it puts the rest back, and the pin stays.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.toggle_session_pin(&key(&list[2]), cx);
        })
    });
    click(cx, handle, "session-archive-undo", "session-archive-undo");
    assert!(mark_of(cx, &view, &list[1]).is_none() && mark_of(cx, &view, &list[3]).is_none() && mark_of(cx, &view, &list[4]).is_none());
    let pinned = mark_of(cx, &view, &list[2]).expect("the pin is a mark of its own");
    assert!(pinned.pinned && !pinned.hidden, "the session is back and the pin that was made since is left: {pinned:?}");
}

