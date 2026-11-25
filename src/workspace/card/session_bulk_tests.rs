//! `Archive all` and `Mark all as read` in the funnel's menu of the Sessions list, through the real input path: the first puts the rows of the list that are not pinned away in ONE press
//! with ONE line and ONE Undo, the second takes the mark `Active again` from every row that has it. Which rows each takes is with its code (`session_bulk`); these say that the funnel
//! offers each line only where it has something to do, and that the window does what it says.

use super::session_archive_tests::{described, key, mark_of, panel, point_at, read_again, settle};
use super::session_older_tests::{five, is_away, the_line};
use super::*;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The funnel of the head opened, and the names of the lines that the runs of the list have in it.
fn funnel_runs(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    click(cx, handle, "session", "sessions-filter");
    drawn(cx, handle, "session-").into_iter().filter(|name| name == "session-archive-all" || name == "session-mark-all-read").collect()
}

/// The line that says a session was put away stays for five seconds (`UNDO_LINE`) at the foot of the window, and in a window of 800 points the funnel's menu reaches the foot too: a press on
/// the last line of the menu would land on the line. Time goes by until it is gone, as a hand that reads the menu first lets it.
fn let_the_undo_line_go(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = crate::workspace::notice::UNDO_LINE + Duration::from_millis(500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_funnel_offers_archive_all_and_mark_all_as_read_only_where_each_has_something_to_do(cx: &mut TestAppContext) {
    let list = five("all-a");
    let (_guard, handle, _view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    assert_eq!(funnel_runs(cx, handle), ["session-archive-all"], "five rows can be put away and none has come back");
    drop(_guard);

    // One was archived and its agent has written to it since: it is back in the list, and there is something to mark read.
    let list = five("all-b");
    let (_guard, handle, view_b) = panel(cx, 244.0, list.clone());
    point_at(cx, handle, "session-earlier-0");
    click(cx, handle, "session-", "session-archive-0");
    let stamp = mark_of(cx, &view_b, &list[0]).expect("it is archived").hidden_at;
    let mut worked_on = list.clone();
    worked_on[0].at = SystemTime::UNIX_EPOCH + Duration::from_millis(stamp + 1);
    read_again(cx, &view_b, worked_on);
    settle(cx, handle);
    assert_eq!(funnel_runs(cx, handle), ["session-archive-all", "session-mark-all-read"], "a row that is back is something to mark read");
}

#[gpui_kit::test]
fn mark_all_as_read_takes_the_mark_of_every_row_that_came_back_in_one_press(cx: &mut TestAppContext) {
    let list = five("all-c");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    // Two are archived, one after the other, and each is written to again since.
    let mut worked_on = list.clone();
    for ix in [0, 1] {
        point_at(cx, handle, "session-earlier-0");
        click(cx, handle, "session-", "session-archive-0");
        // The button of a row holds for a moment after a press: the next one is a press of its own.
        crate::widgets::advance_clock(session_buttons::HOLD + Duration::from_millis(50));
        let stamp = mark_of(cx, &view, &list[ix]).expect("it is archived").hidden_at;
        worked_on[ix].at = SystemTime::UNIX_EPOCH + Duration::from_millis(stamp + 1);
    }
    read_again(cx, &view, worked_on);
    settle(cx, handle);
    let_the_undo_line_go(cx, handle);
    let out = described(cx, &view);
    assert_eq!(out.lines().filter(|line| line.starts_with("session ") && line.contains("back ")).count(), 2, "two rows say they are back: {out}");
    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "session", "session-mark-all-read");
    assert!(mark_of(cx, &view, &list[0]).is_none() && mark_of(cx, &view, &list[1]).is_none(), "nothing is left of the mark on either");
    let out = described(cx, &view);
    assert!(!out.lines().any(|line| line.starts_with("session ") && line.contains("back ")), "no row says it is back: {out}");
    assert!(out.contains("sessions listed: 5"), "the list is as it was, and the five are rows: {out}");
    assert!(drawn(cx, handle, "session-back-").is_empty(), "no mark is drawn on a row");
    assert!(drawn(cx, handle, "session-").iter().all(|name| name != "session-mark-all-read"), "the menu is shut");
    assert_eq!(funnel_runs(cx, handle), ["session-archive-all"], "and there is nothing left to mark read");
}

#[gpui_kit::test]
fn archive_all_puts_away_every_row_but_the_pinned_ones_and_its_undo_brings_them_back_together(cx: &mut TestAppContext) {
    let list = five("all-d");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_session_pin(&key(&list[1]), cx)));
    settle(cx, handle);
    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "session", "session-archive-all");
    cx.executor().run_until_parked();
    let away: Vec<bool> = list.iter().map(|session| is_away(cx, &view, session)).collect();
    assert_eq!(away, [true, false, true, true, true], "the pinned row stays and the four others are put away");
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"], "only the pinned row is a row of the list");
    assert!(the_line(cx, &view).contains("4 sessions"), "{:?}", the_line(cx, &view));
    click(cx, handle, "session-archive-undo", "session-archive-undo");
    assert!(list.iter().enumerate().all(|(at, session)| !is_away(cx, &view, session) && (at == 1) == mark_of(cx, &view, session).is_some()), "all four are back, and only the pin is a mark");
}
