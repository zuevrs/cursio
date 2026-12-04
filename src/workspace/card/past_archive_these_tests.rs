//! `Archive these N` at the end of a project's `More (N)` line in the list of tabs (his A1248g, «они мне мешают визуально. мне как их убирать? в архив?»): ONE press puts away every past session that
//! the first rows leave out, with one Undo, and it is no press of the `More (N)` line it stands in. What it counts is what it does (`session_bulk::left_out_by`: the pinned rows stay).
//! The words are the window's and no test pins them.

use super::past_rows_tests::{column, rows, sessions_of};
use super::session_archive_tests::{ROOT, settle};
use super::*;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn more_has_a_second_press_that_puts_away_what_the_first_rows_leave_out_and_does_not_open_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("these-eight", 8));
    let root = PathBuf::from(ROOT);
    settle(cx, handle);
    assert_eq!(drawn(cx, handle, "session-more"), ["session-more"], "the project lists three and `More (N)` for the five behind them");
    assert_eq!(drawn(cx, handle, "side-past-archive"), ["side-past-archive"], "and the same line offers to put those five away");
    assert_eq!(view.read_with(cx, |ws, cx| ws.archived_in_list(cx)), 0, "none is put away yet");
    click(cx, handle, "side-past-archive", "side-past-archive");
    cx.run_until_parked();
    settle(cx, handle);
    assert_eq!(view.read_with(cx, |ws, cx| ws.archived_in_list(cx)), 5, "the press put the five away, in one go");
    assert!(!view.read_with(cx, |ws, _| ws.sidebar.past_open.contains(&root)), "and it did not also open the list that the `More (N)` line is the press of");
    assert!(drawn(cx, handle, "side-past-archive").is_empty(), "nothing is left behind the first rows: no `More (N)` and no second press");
    assert!(drawn(cx, handle, "session-more").is_empty(), "the line is gone with them");
    let seen = rows(cx, handle);
    assert_eq!(seen.len(), 3, "the three that were listed are still listed: {seen:?}");
}

#[gpui_kit::test]
fn a_project_with_nothing_behind_its_first_rows_has_no_second_press(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = column(cx, false, sessions_of("these-three", 3));
    settle(cx, handle);
    assert!(drawn(cx, handle, "session-more").is_empty(), "three rows fit: no `More (N)`");
    assert!(drawn(cx, handle, "side-past-archive").is_empty(), "and nothing to put away");
}
