//! The order of the cards that wait for the person (`needs_order`): what asks, then what failed, then what finished unseen, and of two alike the one that has waited longest first. A plain
//! function of the tabs and of how long each has waited, so no window is opened.

use super::*;
use crate::activity::Stand::{self, *};
use Column::*;

fn tab(column: Column, stand: Stand, head: Option<usize>) -> Placed {
    Placed { column, plain: column, stand, head, shell: false }
}

#[test]
fn of_two_cards_that_wait_alike_the_one_that_waited_longest_is_first_in_the_first_tray() {
    let tabs = [tab(NeedsInput, NeedsYou, None), tab(NeedsInput, NeedsYou, None), tab(NeedsInput, NeedsYou, None)];
    assert_eq!(lay_out_waiting(&tabs, &[10, 500, 60]).by_col[0], [1, 2, 0]);
    assert_eq!(lay_out_waiting(&tabs, &[40, 40, 40]).by_col[0], [0, 1, 2], "cards that waited alike keep the order of the tabs");
    assert_eq!(lay_out(&tabs).by_col[0], [0, 1, 2], "with no waits told, the order of the tabs stands");
}

#[test]
fn what_asks_still_comes_before_what_finished_however_long_the_other_waited() {
    let tabs = [tab(NeedsInput, Unread, None), tab(NeedsInput, Failed, None), tab(NeedsInput, NeedsYou, None)];
    assert_eq!(lay_out_waiting(&tabs, &[90_000, 20, 1]).by_col[0], [2, 1, 0]);
}

#[test]
fn under_a_head_the_card_that_waited_longest_comes_first_of_two_alike() {
    // 0 works and began 1 and 2, which finished unseen, and 3, which works.
    let tabs = [tab(Working, Running, None), tab(NeedsInput, Unread, Some(0)), tab(NeedsInput, Unread, Some(0)), tab(Working, Running, Some(0))];
    let laid = lay_out_waiting(&tabs, &[0, 5, 99, 0]);
    assert_eq!(laid.kids[0], [2, 1, 3]);
    assert_eq!(laid.by_col[0], [0, 2, 1, 3], "the family stands whole in the tray of the member that wants a look");
}

#[test]
fn the_cards_of_what_is_at_work_keep_the_order_of_the_tabs_whatever_waits_are_told() {
    let tabs = [tab(Working, Running, None), tab(Working, Running, None), tab(Working, Running, None)];
    assert_eq!(lay_out_waiting(&tabs, &[0, 7, 50]).by_col[1], [0, 1, 2]);
}
