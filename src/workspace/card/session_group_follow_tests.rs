//! The past rows of the list of tabs follow the key ring (b3725). The Sessions panel turns its own list to the row that a key walked to (`session_follow_tests`); where the
//! sessions are rows of the list of tabs the scroll area is the list's, and the walk left it alone, so the ring went to rows that were under the foot of the window and
//! were not even built. Mended to the new fact (his A1089a, rule 8): the rows are the list's own and no group holds them.

use super::past_rows_tests::{keyboard_in_the_pane, press, sessions_of, window_of};
use super::session_archive_tests::settle;
use super::session_keys_tests::ringed;
use super::*;
use crate::config::TabsLayout;
use gpui_kit::{Entity, TestAppContext};

/// The box of the scroll area of the list of tabs (left, top, width, height): what is seen of the list is what is inside it.
fn list_box(cx: &mut TestAppContext, view: &Entity<Workspace>) -> [f32; 4] {
    view.read_with(cx, |ws, _| {
        let bounds = ws.sidebar.scroll.bounds();
        [f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height)]
    })
}

/// Whether `row` lies whole in `list`, give or take a point (a box is written in whole points).
fn inside(row: [f32; 4], list: [f32; 4]) -> bool {
    row[1] >= list[1] - 1.0 && row[1] + row[3] <= list[1] + list[3] + 1.0
}

#[gpui_kit::test]
fn a_key_that_walks_the_past_rows_turns_the_list_to_the_row_it_stops_at(cx: &mut TestAppContext) {
    // Thirty tabs fill the list, and sixty sessions are the rows under them: all listed, so the walk is as long as the rows.
    let (_guard, handle, view) = window_of(cx, TabsLayout::Vertical, true, 30, sessions_of("walk", 60));
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            // Mended to the new fact (b3722, the Sessions pack a part five): `more` is how many rows were asked for after the first ones, and every row is listed at `READ_ALL`.
            ws.files.card.more = READ_ALL;
            cx.notify();
        })
    });
    settle(cx, handle);
    keyboard_in_the_pane(cx, handle, &view);
    // The keyboard goes into the rows (Down from the foot's filter does this).
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.enter_session_rows(window, cx))).expect("the window is open");
    settle(cx, handle);
    let list = list_box(cx, &view);
    for step in 1..=50 {
        press(cx, handle, "down");
        let list = list_box(cx, &view);
        let ring = ringed(cx, handle).unwrap_or_else(|| panic!("{step} rows down: the row that has the ring is not drawn"));
        assert!(inside(ring, list), "{step} rows down the ring is on a row that is not seen: {ring:?} in {list:?}");
    }
    for step in 1..=50 {
        press(cx, handle, "up");
        let ring = ringed(cx, handle).unwrap_or_else(|| panic!("{step} rows back up: the row that has the ring is not drawn"));
        assert!(inside(ring, list_box(cx, &view)), "{step} rows back up the ring is on a row that is not seen: {ring:?} in {list:?}");
    }
}
