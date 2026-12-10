//! The way back to the latest asked of the numbers of the list (`latest::pill`), with no window and no clock: the reader is above the end when the list does not follow it and
//! its end is further below its box than `RETAKE` points, in every frame, whichever row was drawn in the frame before. The pill is not told of rows any more: the last row of
//! an answer that is being written is not drawn in some frames, and a rule that asked for it blinked the pill over the field while the owner scrolled (three times he said so).
//! Nothing else holds it back: no end is kept for the reader by anything but the list. What a window does is `window_tests/pill_while_scrolling.rs`; this pins the rule.

use crate::chat_ui::latest::{Look, pill};
use crate::chat_ui::scroller::RETAKE;

fn look(following: bool, below: f32, hands: u32) -> Look {
    Look { following, below, hands }
}

#[test]
fn a_list_that_follows_its_end_is_at_it_whatever_its_numbers_say() {
    for below in [0.0, 0.4, RETAKE, 30.0, 900.0] {
        assert!(!pill(look(true, below, 3)), "{below} points below the box, and the list follows its end: the reader is at it");
    }
}

#[test]
fn the_reader_is_above_the_end_when_the_end_is_further_below_the_box_than_the_retake_and_not_before() {
    assert!(!pill(look(false, 0.0, 1)), "at the end");
    assert!(!pill(look(false, RETAKE, 1)), "RETAKE points above it: the list takes the end for a hand that comes down to it, so the button is not there either");
    assert!(pill(look(false, RETAKE + 0.1, 1)), "a little further than that");
    assert!(pill(look(false, 1500.0, 1)), "and far from it");
}

#[test]
fn the_word_is_the_same_in_every_frame_where_the_numbers_are_the_same_side_of_the_retake() {
    // A reader 300 points above the end of an answer that grows three points in a frame, and a box that is a few points taller or shorter for a blink (a dock, a bar):
    // no frame is a frame without the way back, whichever row was drawn in it, for nothing of the rows is asked.
    for frame in 0..200 {
        let wobble = [0.0, 3.0, -3.0, 0.0][frame % 4];
        assert!(pill(look(false, 300.0 + 3.0 * frame as f32 + wobble, 1)), "frame {frame}: the reader is above the end, and the way back is up");
    }
    // And a reader who stands within RETAKE points of the end while the box wobbles: no frame has it.
    for frame in 0..200 {
        let wobble = [0.0, 1.0, 3.9, 2.0][frame % 4];
        assert!(!pill(look(false, wobble, 1)), "frame {frame}: the reader is at the end, and the way back is not up");
    }
}

#[test]
fn a_thread_that_opens_away_from_its_end_has_the_way_back_from_its_first_frame() {
    assert!(pill(look(false, 800.0, 0)), "it opened up in the conversation: nothing took the reader from the end, and the way back is the first thing the numbers say");
}

#[test]
fn what_the_list_was_told_of_the_hand_changes_nothing_in_the_word() {
    for hands in [0, 1, 7, 900] {
        assert!(pill(look(false, 96.0, hands)), "{hands} moves of a hand: the numbers say the same");
        assert!(!pill(look(false, 3.0, hands)), "{hands} moves of a hand, within RETAKE points of the end: no way back");
        assert!(!pill(look(true, 96.0, hands)), "{hands} moves of a hand, and the list follows its end");
    }
}
