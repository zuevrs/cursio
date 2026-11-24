//! `More sessions` as Cursor's list does it (b3722, his A1065a-b; Cursor's list shows five rows at first, twenty in the flat mode and eight more at each press): a press lists a batch of rows and not every
//! row there is, the line stays while some are not listed, and when all are `Show fewer` folds them back. A key presses the line and the ring goes to the first row that came.
//! The window is a real one, with the real input path.

use super::session_archive_tests::{panel, past, settle};
use super::session_keys_tests::{focus_the_list, press_key};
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
    cx.update(|cx| view.read(cx).files.card.scroll_sessions.scroll_to_bottom());
    settle(cx, handle);
}

/// What the list has picked, as a place in the walk.
fn pick(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).files.card.session_pick)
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

#[gpui_kit::test]
fn the_key_that_presses_more_sessions_puts_the_ring_on_the_first_row_that_came_and_the_walk_comes_to_the_line_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, thirty());
    settle(cx, handle);
    focus_the_list(cx, handle, &view);

    // The twelve rows and then the line are the stops: End is the line.
    press_key(cx, handle, "end");
    assert_eq!(pick(cx, &view), 12, "the line `More sessions` is the one stop under the twelve rows");
    press_key(cx, handle, "enter");
    assert_eq!(listed(cx, &view), 20, "Enter lists a batch of eight");
    assert_eq!(pick(cx, &view), 12, "the ring is on the first row that came");

    // The line is under the twenty rows now, and the walk reaches it again.
    press_key(cx, handle, "end");
    assert_eq!(pick(cx, &view), 20, "the line stands under the twenty");
    press_key(cx, handle, "enter");
    assert_eq!(listed(cx, &view), 28);
    assert_eq!(pick(cx, &view), 20, "the ring is on the first row of the second batch");
}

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
