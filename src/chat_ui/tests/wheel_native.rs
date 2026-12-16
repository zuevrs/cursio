//! What a wheel of Windows says to the Thread, as numbers (no window). GPUI's Windows layer turns a turn of `units` (the high word of `wParam`, 120 to a notch) into `units / 120` times the lines that the person's
//! setting asks of a notch (`events.rs`, `handle_mouse_wheel_msg`), so a wheel that turns in finer steps than a notch says a part of a line in each event, and no event carries what the one before it left over.
//! The Thread's glide (`scroller/wheel.rs`) takes each event as it comes: the events are one move, and the move is the sum of what they said. The window draws the same (`window_tests/wheel_native.rs`).

use crate::chat_ui::scroller::wheel::{Room, Wheel};
use gpui_kit::{ScrollDelta, point, px};
use std::time::{Duration, Instant};

/// A line of the window of the tests.
const LINE: f32 = 26.0;

/// A list with room to go either way for a long time.
const OPEN: Room = Room { up: 100_000.0, down: 100_000.0 };

fn at(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

/// What the Windows layer says for a turn of `units` of the wheel when the setting is `lines` to a notch: more than nothing for a turn away from the hand (the rows go down, towards the start of the Thread).
fn says(units: i32, lines: u32) -> ScrollDelta {
    ScrollDelta::Lines(point(0.0, (units as f32 / 120.0) * lines as f32))
}

/// What the listener of the Thread asks of its move for a turn (`scroller.rs`, `wheel_glide`): points, later in the Thread when more than nothing.
fn by(delta: ScrollDelta, line: f32) -> f32 {
    -f32::from(delta.pixel_delta(px(line)).y)
}

/// The way of a turn is the way of its sign, whatever its size, and its size is what it says: a turn away from the hand goes to the start of the Thread, one towards it to the end, a part of a notch is that part of the
/// points of a notch, and a turn that says no lines is no move.
#[test]
fn the_way_of_a_turn_is_its_sign_and_its_size_is_what_it_says_at_any_unit() {
    for units in [1, 3, 12, 30, 120, 360, 3600] {
        let (away, towards) = (by(says(units, 3), LINE), by(says(-units, 3), LINE));
        assert!(away < 0.0 && towards > 0.0, "{units} units: away {away}, towards {towards}");
        assert!((towards - units as f32 / 120.0 * 3.0 * LINE).abs() < 1e-3 * towards, "{units} units are {} of a notch of 78 points: {towards}", units as f32 / 120.0);
        assert!((away + towards).abs() < 1e-3, "the same turn the other way is the same points: {away} and {towards}");
    }
    assert_eq!(by(says(0, 3), LINE), 0.0, "no units are no points");
    let mut wheel = Wheel::default();
    assert!(!wheel.tick(by(says(0, 3), LINE), OPEN, Instant::now()), "and no move");
    assert!(!wheel.is_going());
}

/// A wheel that turns in units finer than a notch says a part of a notch in each event, and a hand that spins it says many in the time of one notch of a coarse wheel: the move that follows them is the one move that
/// their sum says (not one that each begins), the rows are never taken past it or back from it on the way, and it ends a move's time after the last event, on the sum to the last bit.
#[test]
fn the_events_of_a_wheel_that_turns_in_fine_units_are_one_move_that_adds_up_to_what_they_said() {
    // (units in an event, milliseconds between events): six notches, 720 units, as fast as each wheel is spun.
    for (units, every) in [(1, 1u64), (3, 1), (12, 10), (30, 4), (60, 8), (120, 16)] {
        let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
        let (each, total) = (by(says(-units, 3), LINE), 6.0 * by(says(-120, 3), LINE));
        let last = (720 / units as u64 - 1) * every;
        let (mut over, mut before) = (None, 0.0);
        for ms in 0..=last + 400 {
            let now = at(start, ms);
            if ms <= last && ms.is_multiple_of(every) {
                assert!(wheel.tick(each, OPEN, now), "{units} units: the move takes the event at {ms} ms");
            }
            let step = wheel.step(now);
            given += step.by;
            assert!(given <= total + 0.01, "{units} units: the rows are never taken past what was said: {given} at {ms} ms");
            assert!(given >= before - 0.0001, "{units} units: and never back from it: {given} after {before} at {ms} ms");
            before = given;
            if !step.more && over.is_none() {
                over = Some(ms);
            }
        }
        let over = over.expect("the move ends");
        assert!((given - total).abs() < 0.01, "{units} units: all of what was said, to the last bit: {given} for {total}");
        assert!(over > last && over <= last + 300, "{units} units: over a move's time after the last event, at {last} ms, and not before it: {over} ms");
    }
}

/// What a frame hears is one event of the sum: the events that come before the frame that is drawn are added to the move as they come, and the rows are where one event of their sum would have put them, millisecond by millisecond.
#[test]
fn the_events_that_come_before_a_frame_are_one_event_of_their_sum() {
    // A hundred and twenty units, in the order that a hand may spin them.
    let parts = [5, 17, 1, 40, 3, 54];
    assert_eq!(parts.iter().sum::<i32>(), 120);
    let (mut one, mut many, start) = (Wheel::default(), Wheel::default(), Instant::now());
    assert!(one.tick(by(says(-120, 3), LINE), OPEN, start));
    for units in parts {
        assert!(many.tick(by(says(-units, 3), LINE), OPEN, start), "the move takes {units} units");
    }
    let (mut a, mut b) = (0.0, 0.0);
    for ms in 0..=400 {
        a += one.step(at(start, ms)).by;
        b += many.step(at(start, ms)).by;
        assert!((a - b).abs() < 0.01, "at {ms} ms the rows are where one turn of the sum puts them: {a} and {b}");
    }
    assert!((a - 78.0).abs() < 0.01 && (b - 78.0).abs() < 0.01, "a notch of three lines of 26 points: {a} and {b}");
}

/// The least that Windows can say is a move and not nothing: a unit of 120 to a notch at the setting of one line is a hundred and twentieth of a line, a fifth of a point, and more than twenty times what a move is not worth (`NOTHING`).
#[test]
fn the_least_that_windows_can_say_is_a_move_and_not_nothing() {
    let least = by(says(-1, 1), LINE);
    assert!((least - LINE / 120.0).abs() < 1e-4, "{least}");
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    assert!(wheel.tick(least, OPEN, start), "the move takes it");
    for ms in 0..=300 {
        given += wheel.step(at(start, ms)).by;
    }
    assert!((given - least).abs() < 1e-4, "and gives the rows all of it: {given} for {least}");
}

/// A hand that goes towards the end in fine steps lands where the end is, and no farther: the list takes the end when what is left is a few points (`RETAKE`), and the events that come when the move is on its way to
/// the end are the move's, which no handler under it moves the rows by on top of it. The room is the list's, and shrinks as the rows are given.
#[test]
fn fine_steps_towards_the_end_end_on_the_end_and_no_farther() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    let each = by(says(-1, 3), LINE);
    for ms in 0..=600u64 {
        let now = at(start, ms);
        if ms < 80 {
            assert!(wheel.tick(each, Room { up: 300.0 + given, down: 10.0 - given }, now), "the move takes the event at {ms} ms, the room that is left being {}", 10.0 - given);
        }
        given += wheel.step(now).by;
        assert!(given <= 10.001, "the rows are never taken past the end: {given} at {ms} ms");
    }
    assert!((given - 10.0).abs() < 0.001, "eighty events of 0.65 points, which are 52 points, are held to the 10 that the list has, and they end on its end: {given}");
}

/// A turn the other way, in the middle of a spin, lets go of what was left and turns the rows from where they are by what it says: they are never taken on past where they were at the turn, they go back and keep going,
/// and they end that much back from where they were turned.
#[test]
fn a_fine_turn_the_other_way_turns_the_move_from_where_the_rows_are_by_what_it_says() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    let (forward, back) = (by(says(-12, 3), LINE), by(says(12, 3), LINE));
    assert!(forward > 0.0 && back < 0.0 && (forward + back).abs() < 1e-4);
    let (mut turning, mut places) = (0.0, Vec::new());
    for ms in 0..=600u64 {
        let now = at(start, ms);
        if ms < 50 && ms.is_multiple_of(5) {
            assert!(wheel.tick(forward, OPEN, now), "the move takes the event at {ms} ms");
        }
        if ms == 50 {
            assert!(wheel.tick(back, OPEN, now), "the move takes the turn back");
        }
        given += wheel.step(now).by;
        if ms == 50 {
            turning = given;
        }
        if ms > 50 {
            places.push(given);
        }
    }
    assert!(turning > 3.0 && turning < 10.0 * forward, "the rows were on their way at the turn: {turning} of {}", 10.0 * forward);
    assert!(places.iter().all(|place| *place <= turning + 0.001), "the rows are never taken on past where they were at the turn ({turning}): {places:?}");
    assert!(places.windows(2).all(|pair| pair[1] <= pair[0] + 0.0001), "they go back and keep going");
    assert!((given - (turning + back)).abs() < 0.001, "and they end where the turn says, {back} back from where they were turned: {given} for {}", turning + back);
}

/// A notch is its lines of the window, at every setting that Windows has for a notch (one line to a hundred) and at every size of the window's text: the glide takes it and gives the rows all of it. A swipe that is
/// said in points is its points whatever the size of a line.
#[test]
fn a_notch_is_its_lines_of_the_window_at_every_setting_and_every_size_of_a_line_and_points_are_points() {
    for lines in [1u32, 2, 3, 5, 10, 20, 100] {
        for line in [20.0f32, 25.89, 32.5, 39.0, 52.0] {
            let notch = by(says(-120, lines), line);
            assert!((notch - lines as f32 * line).abs() < 1e-3 * notch, "{lines} lines of {line} points: {notch}");
            let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
            assert!(wheel.tick(notch, OPEN, start), "{lines} lines of {line} points: the move takes the notch");
            for ms in 0..=500 {
                given += wheel.step(at(start, ms)).by;
            }
            assert!((given - notch).abs() < 1e-3 * notch, "{lines} lines of {line} points: all of it, to the last bit: {given} for {notch}");
            assert!(!wheel.is_going(), "{lines} lines of {line} points: and the move is gone");
        }
    }
    for line in [20.0f32, 26.0, 52.0] {
        let swipe = ScrollDelta::Pixels(point(px(3.0), px(-12.5)));
        let points = swipe.pixel_delta(px(line));
        assert_eq!((f32::from(points.x), f32::from(points.y)), (3.0, -12.5), "points are points at a line of {line}");
    }
}

/// What the glide does with a notch of a wheel that the system turns one screen at a time if it is counted in lines, as the Windows layer says it: four billion lines of the window are far more than any Thread has, so the
/// move takes the whole of the room that the list has, and the reader is at the end of the Thread after one notch. This is what `wheel::screens` keeps from the glide (`scroller/screen_wheel.rs`); the glide itself is as it
/// was and holds a move to the room, which is right for lines.
#[test]
fn a_notch_of_a_wheel_at_a_screen_at_a_time_counted_in_lines_would_take_the_whole_room_of_the_list() {
    let (mut wheel, start, mut given) = (Wheel::default(), Instant::now(), 0.0);
    let notch = by(says(-120, u32::MAX), LINE);
    assert!(notch > 1.0e11, "a notch says more than a hundred billion points: {notch}");
    assert!(wheel.tick(notch, OPEN, start), "the move takes it");
    for ms in 0..=1500 {
        given += wheel.step(at(start, ms)).by;
    }
    assert!((given - OPEN.down).abs() < 100.0, "and gives the rows the whole of the room: {given} for {}", OPEN.down);
}
