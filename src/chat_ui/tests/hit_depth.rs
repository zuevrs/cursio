//! Where a message that the one search found stands in the list (`fix110`, f1): a third of the list's height below its top. The number is
//! `view_find::FOUND_AT` and the rule that uses it `found_up`; when the rule is asked is `Spans::take_aim` (once, for the first row of the
//! item that the search took the list to). The window test of the whole is `window_tests/hit_light.rs`.

use super::*;
use cursor::Spans;
use view_find::{FOUND_AT, found_up};

/// A list that stands from 100 to 700 points down the window, drawn with nothing in it yet.
fn list() -> Spans {
    let mut spans = Spans::default();
    spans.begin(100.0, 700.0);
    spans
}

/// Whether `got` is `Some` of `want`, to what a float of this size keeps.
fn near(got: Option<f32>, want: f32) -> bool {
    got.is_some_and(|got| (got - want).abs() < 0.01)
}

#[test]
fn a_message_is_put_a_third_of_the_lists_height_under_its_top() {
    assert!((FOUND_AT - 1.0 / 3.0).abs() < 1e-6, "a third is where a message is read at ease");
    // 600 points of list, the row 40 under its top (the air of the list and of the row): the point 160 over the row goes to the top, and the row
    // comes down by 160 to stand at 200, a third of 600.
    assert!(near(found_up(600.0, 40.0), 160.0), "{:?}", found_up(600.0, 40.0));
    assert!(near(found_up(900.0, 16.0), 284.0), "{:?}", found_up(900.0, 16.0));
}

#[test]
fn a_list_so_low_that_the_row_stands_deep_enough_already_is_left_as_it_is() {
    // The request must reach over the top of the list to be heeded (the row at 40 and the request at 40 - up, under 0): a third of 150 is 50,
    // which is a step of 10 from where the row stands, and the list would not take it.
    assert_eq!(found_up(150.0, 40.0), None);
    assert_eq!(found_up(0.0, 0.0), None, "a list that has no height has no third");
    assert_eq!(found_up(600.0, 400.0), None, "a row that is deep already is not taken back up");
}

#[test]
fn the_aim_is_for_the_item_that_the_search_named_and_is_spent_by_its_first_row() {
    let mut spans = list();
    assert_eq!(spans.take_aim(5, 140.0), None, "nothing was aimed at");
    spans.aim_at(5);
    assert_eq!(spans.take_aim(4, 140.0), None, "a row of another item says nothing, and does not spend it");
    assert!(near(spans.take_aim(5, 140.0), 160.0), "the first row of the item: 600 points of list, the row 40 under its top");
    assert_eq!(spans.take_aim(5, 140.0), None, "and once: the next frame is the reader's");
}

#[test]
fn a_new_search_aims_again_and_the_last_one_is_the_one_that_counts() {
    let mut spans = list();
    spans.aim_at(5);
    spans.aim_at(9);
    assert_eq!(spans.take_aim(5, 140.0), None, "the item of the first search is no longer the one");
    assert!(near(spans.take_aim(9, 140.0), 160.0));
    spans.aim_at(9);
    assert!(near(spans.take_aim(9, 140.0), 160.0), "the same message again is aimed at again");
}
