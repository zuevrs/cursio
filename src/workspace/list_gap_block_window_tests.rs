//! A block of rows that are not neighbours is taken up as one carry (`list_gap.rs`, b3999): the list closes its one hole over the rows that stood between them by gliding, and does not move
//! those rows in the frame in which the block is picked up. One that is given up goes back the way it came: the hole opens again over the places of the rows that were carried, and the rows
//! between them do not jump when it is over.

use super::list_gap_window_tests::{at, beside_the_list, choose, five, glide, pick_up, release, rows, same, settle};
use crate::gpui::AppContext as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_row_between_two_carried_rows_that_are_not_neighbours_keeps_its_place_at_the_pick_up_and_then_glides_to_the_one_hole(cx: &mut TestAppContext) {
    let opened = five(cx, 9960);
    // A Cmd-click on the third row chooses it with the tab in front, the first: the second row stands between the two of them.
    choose(cx, &opened, 2, false);
    cx.update(|cx| assert_eq!(opened.2.read(cx).chosen.ids().len(), 2, "one and three are chosen"));
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 0);
    let first = rows(cx, &opened);
    assert_eq!(first.keys().copied().collect::<Vec<_>>(), [1, 3, 4], "the two chosen rows are away from the list: {:?}", first.keys().collect::<Vec<_>>());
    for ix in [1, 3, 4] {
        assert!(same(first[&ix][1], before[&ix][1]), "row {ix} has not moved in the first frame of the carry: {:?} for {:?}", first[&ix], before[&ix]);
    }
    // The clock goes on: the hole comes to be one, and the row that stood between the two is where that puts it.
    settle(cx, &opened);
    let last = rows(cx, &opened);
    assert!(!same(last[&1][1], before[&1][1]), "it glided to the place that the one hole gives it: {:?} for {:?}", last[&1], before[&1]);
}

#[gpui_kit::test]
fn a_block_that_is_given_up_goes_back_to_the_places_of_its_rows_and_the_row_between_them_does_not_jump_when_the_hole_is_over(cx: &mut TestAppContext) {
    let opened = five(cx, 9970);
    // The first and the third rows are chosen: the second stands between the two of them.
    choose(cx, &opened, 2, false);
    cx.update(|cx| assert_eq!(opened.2.read(cx).chosen.ids().len(), 2, "one and three are chosen"));
    let before = rows(cx, &opened);
    pick_up(cx, &opened, 0);
    settle(cx, &opened);
    // The pointer takes the hole under the last row, and the block is given up over the panes just beside the list, where nothing takes the tab that is in front. Mended with the tear-off of every tab
    // (b4148): let go over the panes far from the list (this was (900, 500)) the tab is torn out into a window of its own; this one is near, and is given up.
    glide(cx, &opened, at(before[&4], 0.7));
    settle(cx, &opened);
    let beside = beside_the_list(cx, &opened);
    release(cx, &opened, beside);
    let mut last = rows(cx, &opened);
    let mut over = false;
    for _ in 0..80 {
        crate::widgets::advance_clock(std::time::Duration::from_millis(16));
        cx.update_window(opened.1, |_, window, cx| window.render_frame(cx)).unwrap();
        let now = rows(cx, &opened);
        if now.len() == 5 {
            // The first frame with no hole: no row that was drawn a frame before has jumped.
            for ix in [1, 3, 4] {
                assert!(same(now[&ix][1], last[&ix][1]), "row {ix} jumped when the hole was over: {:?} for {:?}", now[&ix], last[&ix]);
            }
            over = true;
            break;
        }
        last = now;
    }
    assert!(over, "the hole is over once the rows are back");
    let after = rows(cx, &opened);
    for ix in 0..5 {
        assert!(same(after[&ix][1], before[&ix][1]), "row {ix} is where it was: {:?} for {:?}", after[&ix], before[&ix]);
    }
}
