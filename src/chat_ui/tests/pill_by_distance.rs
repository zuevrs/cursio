//! The way back to the latest asked of the numbers of the list (`Page::pill`), with no window and no clock: the reader is above the end when the list does not follow it and
//! its end is further below its box than `RETAKE` points, in every frame, whichever row was drawn in the frame before. The pill is not told of rows any more: the last row of
//! an answer that is being written is not drawn in some frames, and a rule that asked for it blinked the pill over the field while the owner scrolled (three times he said so).
//! The one thing that is not the reader's is the end that a page keeps while it owns it, and that is held until a hand has moved the list since the page began (`hands_at`).
//! What a window does is `window_tests/pill_while_scrolling.rs`; this pins the rule.

use crate::chat_ui::page::{Look, Page};
use crate::chat_ui::scroller::RETAKE;

fn look(following: bool, below: f32, hands: u32) -> Look {
    Look { following, below, hands }
}

/// A page that holds, begun when a hand had moved the list `hands` times.
fn holding(hands: u32) -> Page {
    let mut page = Page::default();
    page.hands_at(hands);
    page.begin(5, "the message", 0.0);
    page
}

#[test]
fn a_list_that_follows_its_end_is_at_it_whatever_its_numbers_say() {
    let page = Page::default();
    for below in [0.0, 0.4, RETAKE, 30.0, 900.0] {
        assert!(!page.pill(look(true, below, 3)), "{below} points below the box, and the list follows its end: the reader is at it");
    }
}

#[test]
fn the_reader_is_above_the_end_when_the_end_is_further_below_the_box_than_the_retake_and_not_before() {
    let page = Page::default();
    assert!(!page.pill(look(false, 0.0, 1)), "at the end");
    assert!(!page.pill(look(false, RETAKE, 1)), "RETAKE points above it: the list takes the end for a hand that comes down to it, so the button is not there either");
    assert!(page.pill(look(false, RETAKE + 0.1, 1)), "a little further than that");
    assert!(page.pill(look(false, 1500.0, 1)), "and far from it");
}

#[test]
fn the_word_is_the_same_in_every_frame_where_the_numbers_are_the_same_side_of_the_retake() {
    // A reader 300 points above the end of an answer that grows three points in a frame, and a box that is a few points taller or shorter for a blink (a dock, a bar):
    // no frame is a frame without the way back, whichever row was drawn in it, for nothing of the rows is asked.
    let page = Page::default();
    for frame in 0..200 {
        let wobble = [0.0, 3.0, -3.0, 0.0][frame % 4];
        assert!(page.pill(look(false, 300.0 + 3.0 * frame as f32 + wobble, 1)), "frame {frame}: the reader is above the end, and the way back is up");
    }
    // And a reader who stands within RETAKE points of the end while the box wobbles: no frame has it.
    for frame in 0..200 {
        let wobble = [0.0, 1.0, 3.9, 2.0][frame % 4];
        assert!(!page.pill(look(false, wobble, 1)), "frame {frame}: the reader is at the end, and the way back is not up");
    }
}

#[test]
fn a_page_that_owns_the_end_holds_the_way_back_off_until_a_hand_has_moved_the_list() {
    let page = holding(7);
    assert!(page.holds());
    // The page keeps the room under the end, so the list is above its end for the numbers from the first frame: the reader is at the end of what was said.
    for below in [0.0, 96.0, 400.0] {
        assert!(!page.pill(look(false, below, 7)), "{below} points below the box, and no hand has moved the list since the page began");
    }
    assert!(page.pill(look(false, 96.0 + 80.0, 8)), "a hand moved the list, by a small turn of the wheel: the numbers are the answer, from that very frame");
    assert!(page.pill(look(false, 96.0, 8)), "and they are, wherever the hand left it");
    assert!(!page.pill(look(false, 3.0, 9)), "a hand that came down to within RETAKE points of the end: no way back");
    assert!(!page.pill(look(true, 0.0, 9)), "and the list follows the end again");
}

#[test]
fn the_room_that_a_page_left_is_the_pages_end_until_a_hand_moves_the_list() {
    let mut page = Page::default();
    page.hands_at(2);
    page.leaves_room(true);
    assert!(!page.pill(look(false, 96.0, 2)), "the page let go and left its room while the reader is up (a click that selected words did that): the end is still the page's");
    assert!(page.pill(look(false, 96.0, 3)), "a hand moved the list: the numbers");
    page.leaves_room(false);
    assert!(page.pill(look(false, 96.0, 2)), "the room is the rest's own again: the numbers alone, with no hand to wait for");
}

#[test]
fn a_thread_that_no_page_ever_owned_has_the_way_back_from_its_first_frame_when_it_opens_away_from_its_end() {
    let page = Page::default();
    assert!(page.pill(look(false, 800.0, 0)), "it opened up in the conversation: nothing took the reader from the end, and the way back is the first thing the numbers say");
}

#[test]
fn a_page_is_held_against_the_count_of_hands_it_began_with() {
    let mut page = holding(5);
    assert!(page.pill(look(false, 500.0, 6)), "a hand moved the list for the first page");
    // The next message gets its page: the hand that moved the list before it is not held against it.
    page.hands_at(6);
    page.begin(7, "the next message", 0.0);
    assert!(!page.pill(look(false, 96.0, 6)), "no hand has moved the list since the second page began");
    assert!(page.pill(look(false, 96.0, 7)), "and one has now");
}

#[test]
fn a_move_that_the_page_made_is_no_hand_for_the_way_back() {
    // The message rises to its line while the list follows the end, and is then put to stand on it: the list stops following and stands 96 points above its end.
    let mut page = Page::default();
    page.hands_at(4);
    page.begin_gliding(5, "the message", 0.0);
    assert!(!page.pill(look(true, 0.0, 4)), "the list follows the end for the whole of the move");
    assert!(!page.pill(look(false, 96.0, 4)), "the page put the list on its message and no hand did: nothing is asked for");
}
