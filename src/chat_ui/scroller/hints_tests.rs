//! What the scrollbar of the Thread keeps of the heights of its rows (`hints`): the numbers are logic, so these are of the numbers and no picture.

use super::hints::{Extent, Hints, Spot};

const W: f32 = 800.0;

fn near(got: f32, want: f32) -> bool {
    (got - want).abs() < 0.01
}

fn extent(hints: &Hints, top: usize, inset: f32) -> Extent {
    hints.extent(W, top, inset).expect("some rows are not known, so the hints have the numbers")
}

#[test]
fn the_content_is_what_was_drawn_and_the_mean_of_it_for_each_row_that_was_not() {
    let mut hints = Hints::new(10);
    hints.see(W, 10, 4, [100.0, 200.0]);
    let at_five = extent(&hints, 5, 10.0);
    // Two rows of 300 together, eight more at their mean of 150.
    assert!(near(at_five.content, 1500.0), "{at_five:?}");
    // Rows 0 to 3 at the mean, row 4 as drawn, and ten points into row 5.
    assert!(near(at_five.offset, 4.0 * 150.0 + 100.0 + 10.0), "{at_five:?}");
}

#[test]
fn where_every_row_is_known_the_list_is_the_one_to_ask() {
    let mut hints = Hints::new(3);
    hints.see(W, 3, 0, [10.0, 20.0, 30.0]);
    assert_eq!(hints.extent(W, 1, 0.0), None);
    assert_eq!(hints.spot_at(W, 100.0, 5.0), None);
}

#[test]
fn nothing_drawn_at_a_width_is_told_by_the_width_that_was_drawn_last() {
    // Mended to the new fact (the pane of a dock that glides has another width in every frame, and the list's own numbers at a width that it has just been given are of the rows that it
    // has measured there, so the thumb was made small and large again in each frame): where nothing was drawn at a width yet the numbers are those of the width drawn last.
    let mut hints = Hints::new(10);
    hints.see(W, 10, 0, [50.0, 50.0]);
    let here = extent(&hints, 0, 0.0);
    assert_eq!(hints.extent(W + 120.0, 0, 0.0), Some(here));
    assert!(hints.extent(W + 0.001, 0, 0.0).is_some(), "a width that near is the same width");
    assert_eq!(Hints::new(10).extent(W, 0, 0.0), None, "and none is known where nothing was drawn at all");
}

#[test]
fn a_pane_that_has_another_width_in_every_frame_keeps_the_content_it_had() {
    let mut hints = Hints::new(40);
    // A Thread of forty rows of which the first ten were drawn at the first width, 100 points each.
    hints.see(800.0, 40, 0, [100.0; 10]);
    let before = extent(&hints, 5, 0.0);
    assert!(near(before.content, 4000.0), "{before:?}");
    // The pane glides: each frame has its own width, and draws the six rows in sight at it, a line taller for each step.
    let mut last = before.content;
    for step in 1..=12 {
        let width = 800.0 - 20.0 * step as f32;
        let told = hints.extent(width, 5, 0.0).expect("the width before tells it");
        assert!((told.content - last).abs() <= 80.0, "step {step}: {told:?} after {last}");
        hints.see(width, 40, 3, [100.0 + step as f32 * 2.0; 6]);
        last = hints.extent(width, 5, 0.0).expect("some rows are not drawn at it").content;
        assert!((last - told.content).abs() <= 80.0, "step {step}: {last} after {told:?}");
    }
    assert!(last > 3900.0, "the rows that were not drawn again did not go: {last}");
}

#[test]
fn the_hints_know_more_than_a_list_that_forgot_its_rows_holds_and_no_more_than_a_short_thread_has() {
    // A Thread of forty rows of 100 points of which the list holds a box and a little over it (the pane changed its width, and it measures again): the hints know of all that was drawn.
    let mut hints = Hints::new(40);
    hints.see(W, 40, 0, [100.0; 40]);
    assert!(hints.knows_more_than(W, 970.0));
    assert!(hints.knows_more_than(W + 120.0, 970.0), "a width where nothing was drawn yet is told by the width before");
    assert!(!hints.knows_more_than(W, 4000.0), "and none where the list holds all that was drawn");
    // A short Thread that was drawn whole, with a box of the list that holds it: the list's own numbers are the Thread's.
    let mut short = Hints::new(6);
    short.see(W, 6, 0, [100.0; 6]);
    assert!(!short.knows_more_than(W, 600.0 + 400.0));
    assert!(!Hints::new(6).knows_more_than(W, 0.0), "nothing was drawn: nothing is known");
}

#[test]
fn a_width_that_comes_back_has_its_rows_again_and_the_one_unused_longest_is_let_go_first() {
    let mut hints = Hints::new(40);
    for (step, width) in [600.0, 700.0, 800.0, 900.0].into_iter().enumerate() {
        hints.see(width, 40, 0, [10.0 * (step + 1) as f32]);
    }
    assert_eq!(hints.known(600.0), 1, "four widths are kept");
    // 600 is used again, so 700 is now the one that was used longest ago.
    hints.see(600.0, 40, 1, [15.0]);
    hints.see(1000.0, 40, 0, [5.0]);
    assert_eq!(hints.known(700.0), 0, "the fifth width pushed out the one that was used longest ago");
    assert_eq!(hints.known(600.0), 2, "and not the one that came back");
}

#[test]
fn the_row_at_the_end_is_no_part_of_the_mean_for_it_may_hold_the_blank_under_the_end() {
    let mut hints = Hints::new(10);
    // Row 9 is the last and holds a blank of nine hundred points under the message.
    hints.see(W, 10, 8, [100.0, 1000.0]);
    let content = extent(&hints, 8, 0.0).content;
    // Both rows as drawn, and eight at the mean of the first alone.
    assert!(near(content, 1100.0 + 8.0 * 100.0), "{content}");
    // Where only that row is known there is no mean to count the others by.
    let mut alone = Hints::new(10);
    alone.see(W, 10, 9, [1000.0]);
    assert_eq!(alone.extent(W, 9, 0.0), None);
}

#[test]
fn rows_that_were_put_in_or_taken_out_move_the_heights_of_the_rows_after_them() {
    let mut hints = Hints::new(6);
    hints.see(W, 6, 0, [10.0, 20.0, 30.0, 40.0, 50.0, 60.0]);
    // Rows 1 and 2 are replaced by three others: what was known of them is gone, and the heights of rows 3 to 5 are now of rows 4 to 6.
    hints.splice(1..3, 3);
    assert_eq!(hints.known(W), 4);
    let above_row_five = extent(&hints, 5, 0.0).offset;
    // Row 0 as drawn and row 4, which is the old row 3 (40), with rows 1 to 3 at the mean of 10, 40 and 50: the row at the end, 60, is not part of it.
    assert!(near(above_row_five, 10.0 + 40.0 + 3.0 * (100.0 / 3.0)), "{above_row_five}");
    // Rows taken out go the other way.
    hints.splice(0..1, 0);
    assert_eq!(hints.known(W), 3);
}

#[test]
fn rows_that_came_and_went_without_a_word_do_not_leave_heights_past_the_end() {
    let mut hints = Hints::new(10);
    hints.see(W, 10, 6, [10.0, 10.0, 10.0, 10.0]);
    // The list has six rows now (a Thread that was cut short): the four past its end are not of rows that are there.
    hints.see(W, 6, 2, [10.0]);
    assert_eq!(hints.known(W), 1, "only the height of row 2 is of a row that is there");
}

#[test]
fn a_list_made_again_knows_nothing() {
    let mut hints = Hints::new(10);
    hints.see(W, 10, 0, [10.0]);
    hints.reset(50);
    assert_eq!(hints.known(W), 0);
    assert_eq!(hints.extent(W, 0, 0.0), None);
}

#[test]
fn a_place_of_the_thumb_puts_the_list_on_a_row_and_that_row_has_the_place_again() {
    let mut hints = Hints::new(200);
    hints.see(W, 200, 120, [30.0, 80.0, 25.0, 140.0, 60.0, 35.0]);
    let viewport = 500.0;
    let content = extent(&hints, 0, 0.0).content;
    assert!(content > viewport, "{content}");
    let mut offset = 0.0;
    while offset < content - viewport - 2.0 {
        let Some(Spot::Row { item, inset }) = hints.spot_at(W, viewport, offset) else { panic!("a row was wanted for {offset}") };
        let back = extent(&hints, item, inset).offset;
        assert!(near(back, offset), "row {item}, {inset} points in: the thumb stood at {offset} and the row stands at {back}");
        offset += 37.3;
    }
}

#[test]
fn the_thumb_at_the_end_of_its_way_is_the_end_of_the_list_and_one_past_it_is_too() {
    let mut hints = Hints::new(100);
    hints.see(W, 100, 90, [50.0; 10]);
    let viewport = 400.0;
    let content = extent(&hints, 0, 0.0).content;
    assert_eq!(hints.spot_at(W, viewport, content - viewport), Some(Spot::End));
    assert_eq!(hints.spot_at(W, viewport, content * 3.0), Some(Spot::End));
    assert!(matches!(hints.spot_at(W, viewport, content - viewport - 60.0), Some(Spot::Row { .. })));
}

#[test]
fn the_thumb_at_the_start_is_the_first_row_at_its_top() {
    let mut hints = Hints::new(100);
    hints.see(W, 100, 40, [50.0; 10]);
    assert_eq!(hints.spot_at(W, 400.0, 0.0), Some(Spot::Row { item: 0, inset: 0.0 }));
    assert_eq!(hints.spot_at(W, 400.0, -30.0), Some(Spot::Row { item: 0, inset: 0.0 }), "a place before the start is the start");
}

#[test]
fn a_drag_goes_by_the_numbers_it_began_with_and_the_rows_drawn_meanwhile_change_the_next_ones() {
    let mut hints = Hints::new(100);
    hints.see(W, 100, 0, [100.0; 5]);
    let before = extent(&hints, 20, 0.0);
    hints.hold(W);
    // The drag lands on rows that were never drawn, and they turn out taller than the mean.
    hints.see(W, 100, 20, [400.0, 400.0]);
    let during = extent(&hints, 20, 0.0);
    assert_eq!(during, before, "held numbers do not move under the hand");
    hints.release();
    let after = extent(&hints, 20, 0.0);
    assert_ne!(after, before, "once let go the thumb goes by what was drawn");
}

#[test]
fn a_row_has_the_height_that_a_frame_drew_it_at_and_the_list_laid_it_out_at_and_no_other() {
    let mut hints = Hints::new(10);
    hints.see(W, 10, 4, [100.0, 200.0]);
    assert_eq!(hints.height_of(W, 4), Some(100.0), "the list laid it out at this width");
    hints.drew(W, [(3, 60.0), (4, 110.0)]);
    assert_eq!(hints.height_of(W, 3), Some(60.0), "a row over the top that a frame drew has the height that it was drawn at");
    assert_eq!(hints.height_of(W, 4), Some(110.0), "and the last frame that drew a row says how tall it is");
    assert_eq!(hints.height_of(W, 2), None, "a row that was neither laid out nor drawn is not known");
    assert_eq!(hints.height_of(W, 10), None, "nor is a row that the list does not have");
    assert_eq!(hints.height_of(W + 120.0, 3), None, "a height at another width is not the height at this one: nothing is said of what is not known");
}

#[test]
fn the_heights_that_frames_drew_leave_the_numbers_of_the_thumb_as_they_were() {
    let mut hints = Hints::new(10);
    hints.see(W, 10, 4, [100.0, 200.0]);
    let (before, spot) = (extent(&hints, 5, 10.0), hints.spot_at(W, 100.0, 300.0));
    hints.drew(W, [(0, 500.0), (1, 500.0), (2, 500.0), (3, 500.0), (4, 100.0), (5, 200.0)]);
    assert_eq!(extent(&hints, 5, 10.0), before, "the content and the place in it are what the list laid out");
    assert_eq!(hints.spot_at(W, 100.0, 300.0), spot, "and so is the row that a place of the thumb is");
    assert_eq!(hints.known(W), 2, "and so is how many rows were drawn at the width");
}

#[test]
fn rows_that_were_replaced_or_made_again_keep_no_height_that_a_frame_drew() {
    let mut hints = Hints::new(10);
    hints.drew(W, [(0, 10.0), (1, 20.0), (2, 30.0), (3, 40.0)]);
    hints.splice(1..3, 1);
    assert_eq!(hints.height_of(W, 0), Some(10.0));
    assert_eq!(hints.height_of(W, 1), None, "the rows that were replaced have none, and the row that came in their place has none of theirs");
    assert_eq!(hints.height_of(W, 2), Some(40.0), "the row after them has its own height at its new number");
    assert_eq!(hints.height_of(W, 3), None);
    hints.reset(5);
    assert_eq!(hints.height_of(W, 0), None, "a list that was made again has none");
    hints.drew(W, [(0, 10.0)]);
    assert_eq!(hints.height_of(W, 0), Some(10.0), "and the rows that it draws have theirs");
}

