//! `More sessions` as Cursor's list does it (b3722, his A1065a-b; Cursor's list shows five rows at first, twenty in the flat mode and eight more at each press): a press lists a batch of rows and not every
//! row there is, the line stays while some are not listed, and when all are `Show fewer` folds them back. A key presses the line and the ring goes to the first row that came.
//! The window is a real one, with the real input path. This is the card of the strip (its tabs are along the top): the list of tabs lists three rows of a project and ONE press lists all the rest
//! (his A1234b, `list_rest_shown`, the pure test below; its window is `past_rows_tests`), and the card keeps its batches.

use super::session_archive_tests::{panel, past, settle};
use super::*;
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// Thirty sessions, newest first: twelve show before `More sessions`.
fn thirty() -> Vec<sessions::Past> {
    (0..30).map(|n| past(&format!("more-{n}"), &format!("Session number {n:02}"), 10 + n)).collect()
}

/// How many rows of the sessions that are over the list has now, as the keys walk them.
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let root = ws.sessions_root().expect("the panel is of a folder");
            ws.shown_earlier_rows(&root, cx).len()
        })
    })
}

/// The list scrolled to its foot, as the wheel would, so that the line under the last row is in view whatever the height of the window: the press of a mouse lands on what is
/// drawn there, and the longer the list the further down that line stands.
fn scroll_to_foot(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update(|cx| view.read(cx).sidebar.scroll.scroll_to_bottom());
    settle(cx, handle);
}

#[gpui_kit::test]
fn each_press_of_more_sessions_lists_eight_more_rows_and_when_all_are_there_show_fewer_folds_them_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, thirty());
    settle(cx, handle);
    assert_eq!(listed(cx, &view), 12, "twelve show at first");

    for (presses, shown) in [(1, 20), (2, 28)] {
        scroll_to_foot(cx, handle, &view);
        click(cx, handle, "session-", "session-more");
        settle(cx, handle);
        assert_eq!(listed(cx, &view), shown, "after {presses} press(es) of More sessions");
        assert!(spots(cx, handle, "session-").contains_key("session-more"), "the line stays while some rows are not listed");
    }

    // Two are left and a batch is eight: the third press lists them, the line is gone and the way back is there.
    scroll_to_foot(cx, handle, &view);
    click(cx, handle, "session-", "session-more");
    settle(cx, handle);
    assert_eq!(listed(cx, &view), 30, "the last press lists what is left");
    let boxes = spots(cx, handle, "session-");
    assert!(!boxes.contains_key("session-more") && boxes.contains_key("session-fewer"), "all are listed, so `Show fewer` is the line: {:?}", boxes.keys().collect::<Vec<_>>());

    scroll_to_foot(cx, handle, &view);
    click(cx, handle, "session-", "session-fewer");
    settle(cx, handle);
    assert_eq!(listed(cx, &view), 12, "Show fewer folds the list back to its first rows");
    assert!(spots(cx, handle, "session-").contains_key("session-more"), "and `More sessions` is there again");
}

/// What a project lists under its tabs while `More (N)` is shut and once it is pressed, and when the way back is there.
#[test]
fn a_project_lists_three_rows_a_press_lists_the_rest_and_one_row_is_never_left_alone() {
    let free = Filter::default();
    let words = Filter { text: "loader".into(), ..Filter::default() };

    // (rows under the pinned ones, whether `More (N)` was pressed) -> rows listed.
    for (rest, open, listed) in [(30, false, 3), (30, true, 30), (5, false, 3), (4, false, 4), (3, false, 3), (2, false, 2), (0, false, 0), (0, true, 0)] {
        assert_eq!(list_rest_shown(open, &free, rest), listed, "{rest} rows, pressed: {open}");
    }
    assert_eq!(list_rest_shown(false, &words, 200), 200, "a filter looks through every row that was read");
    assert_eq!(LIST_SHOWN, 3, "the same three for every project, the one in front too");

    // The way back stands only where the rest is listed, more than the first rows (and the one that is never left behind) are there and no filter is at work.
    assert!(list_folds_back(true, &free, 30));
    assert!(!list_folds_back(false, &free, 30), "nothing was pressed");
    assert!(!list_folds_back(true, &words, 30), "a filter has no shorter list to go back to");
    assert!(!list_folds_back(true, &free, LIST_SHOWN + 1), "the first rows are all there are: the fourth is listed with them");
    assert!(list_folds_back(true, &free, LIST_SHOWN + 2));
}

// DELETED (his A1089a, rule 8): panel-only behaviour: the paging of the panel's list with `More sessions` and `Show fewer`, its fold at the foot, the click on the room under its rows, and its rows' own sizes. The list's group `Earlier` shows its rows whole and keeps archived ones behind the funnel's switch.
#[test]
fn a_batch_is_eight_rows_one_row_is_never_left_alone_under_the_line_and_a_filter_lists_every_row_it_read() {
    let free = Filter::default();
    let words = Filter { text: "loader".into(), ..Filter::default() };

    // (rows under the days, rows asked for after the first twelve) -> rows listed.
    for (rest, more, listed) in [(30, 0, 12), (30, 8, 20), (30, 16, 28), (30, 24, 30), (30, 999, 30), (14, 0, 12), (5, 0, 5)] {
        assert_eq!(rest_shown(more, &free, rest), listed, "{rest} rows under the days, {more} asked for");
    }
    // Where one row would stand alone under the line it is listed, for Cursor's list does not leave one hidden.
    for (rest, more) in [(13, 0), (21, 8), (29, 16)] {
        assert_eq!(rest_shown(more, &free, rest), rest, "{rest} rows, {more} asked for: the one that would be left is listed");
    }
    assert_eq!(rest_shown(0, &words, 200), 200, "a filter looks through every row that was read");

    // What the next press lists is what the line says in the list of tabs (`Show N more`).
    assert_eq!(next_batch(0, &free, 30), MORE_STEP);
    assert_eq!(next_batch(16, &free, 30), 2, "two are left and the press lists them");
    assert_eq!(next_batch(0, &free, 21), MORE_STEP + 1, "a batch and the one row that would be left alone");

    // The way back stands only where a press was made, more than the first rows are there and no filter is at work.
    assert!(folds_back(24, &free, 30));
    assert!(!folds_back(0, &free, 30), "nothing was pressed");
    assert!(!folds_back(24, &words, 30), "a filter has no shorter list to go back to");
    assert!(!folds_back(8, &free, SHOWN), "the first rows are all there are");
}
