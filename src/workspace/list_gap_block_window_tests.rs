//! A block of rows that are not neighbours is taken up as one carry (`list_gap.rs`, b3999): the list closes its one hole over the rows that stood between them by gliding, and does not move
//! those rows in the frame in which the block is picked up.

use super::list_gap_window_tests::{choose, five, pick_up, rows, same, settle};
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
