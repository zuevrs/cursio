//! The air that the list keeps under the last row of a turn that is over (`chat_ui/page.rs`, `Held::air_taken`): an answer that was whole in the room with a few points to
//! spare while the turn worked ends within that air when the turn is over, if its end comes down once it is (what is left of the answer comes into view, the line that ends
//! the turn is drawn), and the line of buttons that stands in its last row would be under the strip over the field.
//! No window here: the frames are told by hand, as in `send_room`; what the window does with them is `window_tests/send_top.rs` (the late answer).

use super::page::{Frame, Page, Why, room_for};
use super::*;

/// The measures of a list whose box is 800 points tall from 100 on, 900 at its bottom.
const TOP: f32 = 100.0;
const BOTTOM: f32 = 900.0;

/// How far the end of the last row comes down once the turn is over, in the frames below: 24 points, the height of the line of buttons, which leaves the end in plain view
/// and short of the air (what the end of a real row does is told by `window_tests/send_top.rs`).
const HANG: f32 = 24.0;

/// A frame in which the message (the item 5) is at its line and 40 points tall, the last row ends at `end` when it was drawn, and the conversation has `items` items.
fn frame(end: Option<f32>, working: bool, items: usize) -> Frame {
    Frame { top: TOP, bottom: BOTTOM, owner: Some((TOP + S4, TOP + S4 + 40.0)), end, items, last: None, working, folds: false, low: None, now: Instant::now(), moves: false, following: false, rest_room: 0.0, keeps: 0.0 }
}

/// Where the end of an answer is that is whole in the room with `spare` points over the line that the list keeps its last row from the foot by.
fn end_with(spare: f32) -> f32 {
    BOTTOM - END - spare
}

/// A page that holds for the item 5 of six, whose row was drawn at its line, in a turn at work whose answer ends `spare` points over that line.
fn holding_with(spare: f32) -> Page {
    let mut page = Page::default();
    page.begin(5, "the message", S4);
    assert!(page.frame(&frame(Some(TOP + S4 + 40.0), true, 6)).is_some());
    assert!(page.frame(&frame(Some(end_with(spare)), true, 6)).is_some());
    page
}

#[test]
fn a_turn_that_ends_with_its_end_in_plain_view_but_short_of_the_air_hands_the_end_to_the_follow() {
    let mut page = holding_with(4.0);
    // The turn is over and the row that ends it is the last, and is not drawn yet: it is looked at in the next frame, with the room that there was.
    assert!(page.frame(&frame(None, false, 7)).is_some());
    assert!(page.holds());
    // It is drawn, and the end has come down: it is in plain view, a few points over the foot and inside the air that the list keeps.
    assert_eq!(page.frame(&frame(Some(end_with(4.0) + HANG), false, 7)), Some(0.0), "no room is under the end in the frame that gives it to the follow");
    assert_eq!(page.why(), Some(Why::Over));
    assert!(!page.holds());
    assert!(page.take_hand_over(), "the list is told to go to the end");
    assert!(!page.take_hand_over(), "and it is told once");
    assert!(!page.follows_the_end(false), "the turn is over: the rest has the end, and it keeps no room under it");
}

#[test]
fn an_end_that_comes_down_into_the_air_after_the_room_was_kept_is_handed_to_the_follow_a_frame_later() {
    let mut page = holding_with(4.0);
    // The frame that sees the turn over has not drawn the row that ends it: the end is where it was, with its air, and the room that the answer did not use is kept.
    assert_eq!(page.frame(&frame(Some(end_with(4.0)), false, 6)), Some(room_for(BOTTOM, end_with(4.0))));
    assert!(page.holds() && page.kept(), "the room is kept");
    assert!(!page.take_hand_over());
    // The end comes down 24 points in the next frame, into the air that the list keeps.
    assert_eq!(page.frame(&frame(Some(end_with(4.0) + HANG), false, 7)), Some(0.0));
    assert_eq!(page.why(), Some(Why::Over));
    assert!(!page.holds());
    assert!(page.take_hand_over(), "the list is told to go to the end");
}

#[test]
fn an_end_that_keeps_its_air_when_the_row_that_ends_the_turn_is_drawn_keeps_the_room() {
    // An answer that left 30 points: the end comes down 24, and 6 of the air that the list keeps is still there.
    let mut page = holding_with(30.0);
    assert!(page.frame(&frame(Some(end_with(30.0)), false, 6)).is_some());
    let end = end_with(30.0) + HANG;
    assert_eq!(page.frame(&frame(Some(end), false, 7)), Some(room_for(BOTTOM, end)));
    assert!(page.holds() && page.kept(), "the room that the answer did not use is kept, as it was");
    assert!(!page.take_hand_over());
}

#[test]
fn a_box_that_gets_shorter_after_the_room_was_kept_does_not_move_the_list() {
    let mut page = holding_with(4.0);
    assert!(page.frame(&frame(Some(end_with(4.0)), false, 6)).is_some());
    // The foot of the list went up by 30 points (a card came over the field): the end has less air than the list keeps, but no row came and nothing grew.
    let shorter = Frame { bottom: BOTTOM - 30.0, ..frame(Some(end_with(4.0)), false, 6) };
    assert_eq!(page.frame(&shorter), Some(room_for(BOTTOM - 30.0, end_with(4.0))));
    assert!(page.holds() && page.kept());
    assert!(!page.take_hand_over(), "a reader is not taken to the end by a box that got shorter");
}
