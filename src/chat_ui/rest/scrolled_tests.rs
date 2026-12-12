//! The room under the last row does not go on easing under a reader who has scrolled: the rows that he reads are where his hand left them (`Room::foot_moved`).
//! What a window does with it, frame by frame, is `window_tests/follow_calm.rs`.

use super::*;

fn after(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

#[test]
fn a_reader_who_scrolled_while_the_room_was_coming_up_is_given_the_room_at_once() {
    let start = Instant::now();
    let mut room = Room::default();
    // The foot moved while the reader followed the end: the room stands 30 points under what is asked for and comes up to it.
    room.foot_moved(Some(-30.0), false);
    assert_eq!(room.drawn(0.0, after(start, 16), true), -30.0, "the frame of the move stands where the rows were");
    let midway = room.drawn(0.0, after(start, 66), true);
    assert!(midway < 0.0 && room.owing(after(start, 66)), "fifty milliseconds later it is still on its way: {midway}");
    // The hand turns: the part that is owed is not eased under a place that is not the end.
    room.foot_moved(None, true);
    assert_eq!(room.drawn(0.0, after(start, 82), true), 0.0, "the room is what is asked for in the next frame");
    assert!(!room.owing(after(start, 82)), "and no frame is asked for");
}

#[test]
fn a_move_of_the_foot_that_the_last_frame_saw_is_not_eased_under_a_reader_who_has_scrolled() {
    let start = Instant::now();
    let mut room = Room::default();
    room.foot_moved(Some(-30.0), true);
    assert_eq!(room.drawn(0.0, after(start, 16), true), 0.0, "no ease begins");
    assert!(!room.owing(after(start, 16)));
}

#[test]
fn a_reader_who_follows_the_end_has_the_move_of_the_foot_eased_as_before() {
    let start = Instant::now();
    let mut room = Room::default();
    room.foot_moved(None, false);
    assert_eq!(room.drawn(38.0, after(start, 16), true), 38.0, "no move of the foot, no ease");
    room.foot_moved(Some(-40.0), false);
    assert_eq!(room.drawn(0.0, after(start, 32), true), -40.0, "the move of the foot is eased in as it was");
    assert!(room.owing(after(start, 32)));
}
