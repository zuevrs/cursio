//! The rows come to their place from where they stood when the page gives the end to the follow (`Room::hands_over_from`, `Room::drawn`, `HAND_OVER`): the arithmetic, no window
//! needed. What a window does with it, frame by frame, is `window_tests/send_top/hand_over.rs`.

use super::*;

fn after(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

#[test]
fn the_rows_stand_where_they_stood_in_the_frame_that_gives_the_end_over_and_rise_to_their_place_without_a_big_step() {
    let start = Instant::now();
    let mut room = Room::default();
    // The end stood 66 points short of the place that the follow keeps for it, and the line of the work keeps 38 under the row: 104 points to rise.
    room.hands_over_from(-66.0);
    assert_eq!(room.drawn(38.0, start, true), -66.0, "the frame that gives the end over is laid out with the room that the rows stood on");
    assert!(room.owing(after(start, 16)), "a frame is asked for while they rise");
    let (mut last, mut steepest) = (-66.0_f32, 0.0_f32);
    for ms in (16..=300).step_by(16) {
        let shown = room.drawn(38.0, after(start, ms), true);
        assert!(shown >= last, "{ms} ms: {shown} is not more than {last}: the rows rise and never sink back");
        steepest = steepest.max(shown - last);
        last = shown;
    }
    assert!(steepest <= 104.0 * 0.12, "no frame takes more than a tenth of the way: the steepest took {steepest} of 104 points");
    assert_eq!(room.drawn(38.0, after(start, 316), true), 38.0, "and the room is what it is to be to the last bit when the time is gone");
    assert!(!room.owing(after(start, 316)) && room.owed.is_none());
}

#[test]
fn rows_that_stood_higher_than_their_place_come_down_to_it_the_same_way() {
    let start = Instant::now();
    let mut room = Room::default();
    // The end had 60 points of air over the place of the follow, and the line keeps 38: the rows come down by 22.
    room.hands_over_from(60.0);
    assert_eq!(room.drawn(38.0, start, true), 60.0);
    let mut last = 60.0_f32;
    for ms in (16..=300).step_by(16) {
        let shown = room.drawn(38.0, after(start, ms), true);
        assert!(shown <= last && shown >= 38.0, "{ms} ms: {shown} is between 38 and {last}");
        last = shown;
    }
    assert_eq!(room.drawn(38.0, after(start, 316), true), 38.0);
}

#[test]
fn where_motion_is_not_wanted_the_rows_are_at_their_place_in_the_frame_that_gives_the_end_over() {
    let start = Instant::now();
    let mut room = Room::default();
    room.hands_over_from(-66.0);
    assert_eq!(room.drawn(38.0, start, false), 38.0);
    assert!(room.owed.is_none() && !room.owing(after(start, 16)), "nothing is owed, and no frame is asked for");
}

#[test]
fn a_bar_that_came_in_the_same_frame_keeps_its_own_place_and_its_own_move() {
    let start = Instant::now();
    let mut room = Room::default();
    room.lay(Some(60.0), start, true);
    // The room gave up the height of a bar (100 points, 60 of room), and the page gave the end over in that frame: what the bar said stands, and comes up over 200 ms.
    room.give_up(-100.0, -40.0);
    room.hands_over_from(-66.0);
    assert_eq!(room.drawn(0.0, start, true), -40.0);
    assert_eq!(room.drawn(0.0, after(start, 216), true), 0.0, "the move of a bar is 200 ms, not the 300 of the hand-over");
}

#[test]
fn a_place_that_is_a_hair_from_the_target_is_no_move() {
    let start = Instant::now();
    let mut room = Room::default();
    room.hands_over_from(37.8);
    assert_eq!(room.drawn(38.0, start, true), 38.0);
    assert!(room.owed.is_none());
}
