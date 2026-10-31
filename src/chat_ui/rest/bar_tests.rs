//! The room under the last row gives up the height of a bar that came over the field (fix153 t4, b488): the arithmetic of `Room::give_up`,
//! `Room::drawn` and `Marks::room_under`. What a window does with it, frame by frame, is `window_tests/bar_stands.rs`.

use super::*;

fn after(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

/// A room that has been `at` for a while, as the end of a turn at work has it.
fn resting(at: f32, start: Instant) -> Room {
    let mut room = Room::default();
    room.lay(Some(at), start, true);
    room
}

#[test]
fn a_bar_that_the_room_can_give_up_to_is_taken_from_it_and_nothing_is_owed() {
    let start = Instant::now();
    let mut room = resting(300.0, start);
    // A bar of 62 points came over the field: the foot of the list moved up by 62, and the last row of that frame stood on 300 less 62.
    room.give_up(-62.0, 238.0);
    assert_eq!(room.to, Some(238.0), "the room that is to be moved with the foot");
    assert_eq!(room.drawn(238.0, after(start, 16), true), 238.0, "the next frame is laid out with the room that is left: no part is missing");
    assert!(room.owed.is_none());
    assert!(!room.owing(after(start, 16)), "and no frame is asked for");
}

#[test]
fn a_bar_that_is_more_than_the_room_has_makes_the_part_that_is_missing_come_up_over_the_leave_time() {
    let start = Instant::now();
    let mut room = resting(60.0, start);
    // 100 points of bar, 60 of room: the rows stood where they were, on a room of less than none (60 less 100).
    room.give_up(-100.0, -40.0);
    assert_eq!(room.to, Some(0.0), "a room is never less than none");
    let first = room.drawn(0.0, after(start, 16), true);
    assert_eq!(first, -40.0, "the frame that lays the room out again stands where the frame of the bar left the rows");
    assert!(room.owing(after(start, 16)), "a frame is asked for while it comes up");
    let mut last = first;
    for ms in (24..=216).step_by(8) {
        let shown = room.drawn(0.0, after(start, ms), true);
        let expected = -40.0 * (1.0 - Tempo::LEAVE.curve.at(((ms - 16) as f32 / 200.0).min(1.0)));
        assert!(shown >= last, "{ms} ms: {shown} is not more than {last}: the rows rise and never sink back");
        assert!((shown - expected).abs() < 0.01, "{ms} ms: {shown}, an ease-out of 200 ms is at {expected}");
        last = shown;
    }
    assert_eq!(last, 0.0, "and is what it is to be to the last bit when the time is gone");
    assert!(!room.owing(after(start, 216)));
    assert!(room.owed.is_none());
}

#[test]
fn the_room_that_the_live_line_keeps_is_where_the_part_that_is_missing_comes_up_to() {
    let start = Instant::now();
    let mut room = resting(60.0, start);
    room.give_up(-100.0, -40.0);
    // The line of what the agent does needs 28 points under the last row whatever the rest asks for: the rows rise to that, by 68 in all.
    assert_eq!(room.drawn(28.0, after(start, 16), true), -40.0);
    assert_eq!(room.drawn(28.0, after(start, 216), true), 28.0);
    assert!(!room.owing(after(start, 216)));
}

#[test]
fn where_motion_is_not_wanted_the_room_is_what_it_is_to_be_at_once() {
    let start = Instant::now();
    let mut room = resting(60.0, start);
    room.give_up(-100.0, 0.0);
    assert_eq!(room.drawn(0.0, after(start, 16), false), 0.0);
    assert!(room.owed.is_none(), "nothing is owed, and no frame is asked for");
    let mut room = resting(60.0, start);
    room.give_up(-100.0, 0.0);
    assert_eq!(room.drawn(28.0, after(start, 16), false), 28.0, "the line's room is there whole in the same frame");
}

#[test]
fn a_bar_that_goes_gives_its_height_back_and_the_rows_stand() {
    let start = Instant::now();
    let mut room = resting(138.0, start);
    // The bar went: the foot moved down by 62 and the last row stood on 138 and 62 more.
    room.give_up(62.0, 200.0);
    assert_eq!(room.to, Some(200.0));
    assert_eq!(room.drawn(200.0, after(start, 16), true), 200.0, "the room that the rest asks for is the one that the rows stood on");
    assert!(!room.owing(after(start, 16)));
}

#[test]
fn a_second_bar_while_the_first_is_still_paid_goes_on_from_where_the_rows_stand() {
    let start = Instant::now();
    let mut room = resting(60.0, start);
    room.give_up(-100.0, -40.0);
    room.drawn(0.0, after(start, 16), true);
    let halfway = room.drawn(0.0, after(start, 116), true);
    assert!(halfway < 0.0 && halfway > -40.0, "{halfway} is on its way");
    // 30 points more of bar in the frame after that one: the rows stood on what the frame laid out, less 30.
    room.give_up(-30.0, halfway - 30.0);
    assert_eq!(room.to, Some(0.0));
    let next = room.drawn(0.0, after(start, 132), true);
    assert!((next - (halfway - 30.0)).abs() < 0.01, "no step: the rows stand where the frame of the second bar left them, {next}");
    let mut last = next;
    for ms in (140..=340).step_by(10) {
        let shown = room.drawn(0.0, after(start, ms), true);
        assert!(shown >= last, "{ms} ms: {shown} is not more than {last}");
        last = shown;
    }
    assert_eq!(last, 0.0, "and the whole of what is owed has come up");
}

#[test]
fn the_last_row_takes_what_the_foot_lost_from_its_room_and_is_never_given_less_than_none_where_motion_is_off() {
    let marks = Marks::default();
    assert_eq!(marks.room_under(300.0, true), 300.0, "with the foot where it was the room is the room");
    marks.shift.set(-62.0);
    let by = crate::scale::design(-62.0);
    assert_eq!(marks.room_under(300.0, true), 300.0 + by, "a bar of 62 points took its height from the room in the very frame that drew it");
    assert_eq!(marks.room_under(30.0, true), 30.0 + by, "and where the room is less the rows stand and the end of the last row goes under the foot of the list");
    assert_eq!(marks.room_under(30.0, false), 0.0, "where motion is off the room is none, the rows are where they belong at once");
    assert_eq!(marks.room_under(300.0, false), 300.0 + by);
    marks.shift.set(41.0);
    assert_eq!(marks.room_under(100.0, true), 100.0 + crate::scale::design(41.0), "a bar that went gives its height back");
}
