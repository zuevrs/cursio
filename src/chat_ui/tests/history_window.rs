//! Which messages the ticks of the strip stand for (`history_rail/window.rs`): a window of at most 31 of them, one tick each, that follows the message that is read, stands still under a pointer
//! and goes along the messages by the wheel. Numbers only; the strip drawn is `window_tests/history_rail.rs`.

use crate::chat_ui::history_rail::window::*;
use crate::chat_ui::history_rail::{LEAST, MOST};
use gpui_kit::{ScrollDelta, point, px};

/// The ticks that a Thread of `count` messages has in a room that holds `fit`: one for each message while they all fit, and what the room holds when they do not.
#[test]
fn one_tick_for_each_message_while_they_fit_and_as_many_as_the_room_holds_when_they_do_not() {
    assert_eq!(MOST, 31, "Cursor's strip has 31 ticks");
    // (messages, the room holds, ticks)
    let table = [(0, 31, 0), (2, 31, 2), (5, 31, 5), (31, 31, 31), (32, 31, 31), (200, 31, 31), (1000, 31, 31), (1000, 16, 16), (50, 3, 3), (2, 3, 2)];
    for (count, fit, want) in table {
        assert_eq!(size(count, fit), want, "{count} messages in a room for {fit}");
    }
    assert!(size(LEAST, 3) == LEAST, "a Thread of two is drawn whole at any height");
}

/// The window put round a message has it in the middle, and never begins before the first message nor so late that a tick has no message.
#[test]
fn a_window_put_round_a_message_has_it_in_the_middle_and_stays_inside_the_messages() {
    // (messages, the one put in the middle, ticks, where the window begins)
    let table = [
        (1000, 999, 31, 969),
        (1000, 0, 31, 0),
        (1000, 500, 31, 485),
        (1000, 15, 31, 0),
        (1000, 16, 31, 1),
        (200, 100, 31, 85),
        (50, 25, 31, 10),
        (50, 49, 31, 19),
        (31, 10, 31, 0),
        (5, 2, 5, 0),
        (40, 20, 16, 12),
        (40, 39, 3, 37),
    ];
    for (count, anchor, ticks, want) in table {
        assert_eq!(centred(count, anchor, ticks), want, "{count} messages, {ticks} ticks, round {anchor}");
    }
}

/// A walk goes a tick at a time and only near an end that has more beyond it; a jump goes to the middle. Every case is a window of 31 over 1000 messages.
#[test]
fn the_window_stands_still_while_a_message_is_read_through_its_middle_and_goes_on_a_tick_at_a_time_at_its_ends() {
    let (size, count) = (31, 1000);
    // (where the window begins, the message that is read, where the window begins after)
    let table = [
        // The middle: nothing moves, whichever way he reads.
        (400, 400 + AHEAD, 400),
        (400, 415, 400),
        (400, 430 - AHEAD, 400),
        // Within the way ahead of the lower end: the window goes on by what is missing, so that the way ahead is in sight.
        (400, 431 - AHEAD, 401),
        (400, 430, 406),
        (400, 431, 407),
        // And the same at the upper end.
        (400, 400 + AHEAD - 1, 399),
        (400, 400, 394),
        (400, 399, 393),
        // At the ends of the Thread there is nothing beyond to keep in sight: the window does not leave the messages.
        (969, 999, 969),
        (969, 997, 969),
        (0, 0, 0),
        (0, 3, 0),
        // A jump of a whole window or more goes to the middle; a walk of less does not (31 under the window is a walk, one more is a jump).
        (400, 600, 585),
        (400, 100, 85),
        (400, 999, 969),
        (400, 0, 0),
        (400, 461, 437),
        (400, 462, 447),
        (400, 369, 363),
        (400, 368, 353),
    ];
    for (start, read, want) in table {
        assert_eq!(follow(start, size, count, read), want, "the window began at {start}, the message {read} is read");
    }
}

/// The message that is followed is always one of the ticks, and a window that cannot move (all the messages are in it) does not.
#[test]
fn the_message_that_is_followed_is_always_a_tick() {
    for count in 1..45 {
        for size in 1..=count.min(MOST) {
            for start in 0..=count - size {
                for anchor in 0..count {
                    let at = follow(start, size, count, anchor);
                    assert!(at + size <= count, "{count} messages, {size} ticks: begins at {at}");
                    assert!((at..at + size).contains(&anchor), "{count} messages, {size} ticks from {start}: the message {anchor} is not in {at}..{}", at + size);
                    if size == count {
                        assert_eq!(at, 0, "a window that has all the messages does not move");
                    }
                }
            }
        }
    }
}

/// A walk moves the window by one tick for each message and no more, wherever it begins.
#[test]
fn reading_on_through_a_long_thread_moves_the_window_one_tick_for_each_message_at_the_most() {
    let (size, count) = (31, 300);
    let mut start = 0;
    for read in 0..count {
        let next = follow(start, size, count, read);
        assert!(next.abs_diff(start) <= 1, "message {read}: from {start} to {next}");
        assert!((next..next + size).contains(&read));
        start = next;
    }
    assert_eq!(start, count - size, "at the last message the window is at the end");
    for read in (0..count).rev() {
        let next = follow(start, size, count, read);
        assert!(next.abs_diff(start) <= 1, "message {read}: from {start} to {next}");
        start = next;
    }
    assert_eq!(start, 0, "and back at the first it is at the beginning");
}

/// The wheel moves the window by whole ticks and never out of the messages.
#[test]
fn the_wheel_moves_the_window_by_ticks_and_never_out_of_the_messages() {
    // (where it begins, ticks the wheel made, where it begins after)
    let table = [(0, 3, 3), (3, -3, 0), (0, -5, 0), (960, 20, 969), (969, 1, 969), (500, -500, 0), (500, 100_000, 969), (500, isize::MIN, 0), (500, isize::MAX, 969)];
    for (start, ticks, want) in table {
        assert_eq!(moved(start, 31, 1000, ticks), want, "from {start} by {ticks}");
    }
    assert_eq!(moved(3, 5, 5, 4), 0, "a window that has all the messages has nowhere to go");
}

/// Small turns of a trackpad add up to ticks, and what does not make one is kept for the next; a turn that is not a number is none.
#[test]
fn small_turns_of_the_wheel_add_up_to_ticks_and_what_is_left_is_kept() {
    let mut left = 0.0;
    let mut all = 0;
    for _ in 0..25 {
        let (ticks, rest) = wheel_ticks(left, 1.0);
        all += ticks;
        left = rest;
    }
    assert_eq!(all, 2, "25 points of a trackpad are two ticks and five points over");
    assert!((left - 5.0).abs() < 1e-4, "{left}");
    // A turn the other way takes the points back first.
    assert_eq!(wheel_ticks(5.0, -25.0), (-2, 0.0));
    // A mouse's notch is many points at once.
    assert_eq!(wheel_ticks(0.0, 60.0), (6, 0.0));
    assert_eq!(wheel_ticks(0.0, -60.0), (-6, 0.0));
    for by in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(wheel_ticks(4.0, by), (0, 0.0), "{by}");
    }
}

/// What a turn of the wheel is in points of the strip: a notch of lines or a swipe of points is what it says, and a notch of a wheel that Windows is set to turn one screen at a time with (it says four
/// billion lines) is the ticks that the strip shows, whatever the strip shows: the way of it is the way of the turn, a part of a notch is that part of those ticks, and none of it is lost in the carry.
#[test]
fn a_notch_of_a_wheel_set_to_a_screen_at_a_time_is_the_ticks_that_the_strip_shows_and_a_notch_of_lines_is_what_it_says() {
    const SCREEN: f32 = u32::MAX as f32;
    let (line, lines) = (px(20.0), |y: f32| ScrollDelta::Lines(point(0.0, y)));
    // Lines and points are the points that they say: a turn that takes the rows down (more than nothing) is towards the earlier messages (less than nothing here).
    assert_eq!(wheel_points(lines(-3.0), line, 31), 60.0);
    assert_eq!(wheel_points(lines(3.0), line, 31), -60.0);
    assert_eq!(wheel_points(lines(3.0), line, 5), -60.0, "the strip that shows fewer ticks has the same lines");
    assert_eq!(wheel_points(ScrollDelta::Pixels(point(px(0.0), px(12.0))), line, 31), -12.0);
    assert_eq!(wheel_points(lines(10_000.0), line, 31), -200_000.0, "what a hand and a setting can say is lines, up to the most that a terminal takes as lines");
    // A notch of a screen at a time is the ticks that the strip shows, `PITCH` points each, as many as the strip has drawn.
    assert_eq!(wheel_points(lines(SCREEN), line, 31), -310.0);
    assert_eq!(wheel_points(lines(-SCREEN), line, 31), 310.0);
    assert_eq!(wheel_points(lines(SCREEN), line, 16), -160.0, "a strip that shows 16 ticks");
    assert_eq!(wheel_points(lines(-SCREEN), line, 0), 10.0, "a strip that shows none is a tick for a notch, and not nothing");
    assert_eq!(wheel_points(lines(100.0 * SCREEN), line, 31), -31_000.0);
    assert_eq!(wheel_points(lines(f32::INFINITY), line, 31), -31_000.0, "a wheel that says infinity is held to the most screens");
    assert_eq!(wheel_points(lines(f32::NEG_INFINITY), line, 31), 31_000.0);
    assert_eq!(wheel_ticks(0.0, wheel_points(lines(f32::NAN), line, 31)), (0, 0.0), "a wheel that says no number moves nothing");
    // The ticks that such a turn makes: whole, and in a Thread of messages never out of them.
    assert_eq!(wheel_ticks(0.0, wheel_points(lines(SCREEN), line, 31)), (-31, 0.0));
    assert_eq!(moved(469, 31, 500, wheel_ticks(0.0, wheel_points(lines(SCREEN), line, 31)).0), 438);
    assert_eq!(moved(469, 31, 500, wheel_ticks(0.0, wheel_points(lines(100.0 * SCREEN), line, 31)).0), 0);
    assert_eq!(moved(3, 31, 500, wheel_ticks(0.0, wheel_points(lines(-100.0 * SCREEN), line, 31)).0), 469);
}

/// A wheel that turns in finer steps than a notch and is set to a screen at a time says a part of a notch in each event: a 128th of it is 31/128 of a tick, and 128 of them, with what is left of
/// each kept for the next, are the 31 ticks of a notch, to the last point, whichever way they turn.
#[test]
fn the_steps_of_a_fine_wheel_set_to_a_screen_at_a_time_add_up_to_the_ticks_of_one_notch() {
    const SCREEN: f32 = u32::MAX as f32;
    let line = px(20.0);
    for way in [1.0, -1.0] {
        let step = ScrollDelta::Lines(point(0.0, way * SCREEN / 128.0));
        assert_eq!(wheel_points(step, line, 31), -way * 2.421875, "a 128th of a notch is 310/128 points");
        let (mut left, mut all) = (0.0, 0);
        for turn in 1..=128 {
            let (ticks, rest) = wheel_ticks(left, wheel_points(step, line, 31));
            all += ticks;
            left = rest;
            assert!(left.abs() < 10.0, "the carry is less than a tick after turn {turn}: {left}");
            assert!((all as f32 * 10.0 + left + way * 2.421875 * turn as f32).abs() < 1e-3, "ticks and carry are what the turns said after turn {turn}");
        }
        assert_eq!((all, left), (-31 * way as isize, 0.0), "128 of them are a notch: its 31 ticks and nothing over");
    }
    // A turn the other way takes the part of a notch that was kept back first.
    let (_, rest) = wheel_ticks(0.0, wheel_points(ScrollDelta::Lines(point(0.0, SCREEN / 128.0)), line, 31) * 3.0);
    assert_eq!(wheel_ticks(rest, wheel_points(ScrollDelta::Lines(point(0.0, -SCREEN / 128.0)), line, 31)), (0, rest + 2.421875));
}

/// A window that has more messages beyond an end is cut there: the outermost tick is the shortest and the next one a little shorter than the rest; the end that has no more is whole,
/// and a strip with every message has no cut at all.
#[test]
fn a_window_is_cut_where_more_messages_lie_beyond_and_whole_where_none_do() {
    // The latest messages of two hundred: nothing lies beyond the last tick.
    let size = 31;
    let first = |t: usize| reach(t, size, 169, 200);
    assert!(first(0) < first(1) && first(1) < 1.0, "the first tick of a window with earlier messages is the shortest");
    assert!((2..size).all(|t| first(t) == 1.0), "the rest are whole");
    // The first messages: nothing lies beyond the first tick.
    let latest = |t: usize| reach(t, size, 0, 200);
    assert!(latest(size - 1) < latest(size - 2) && latest(size - 2) < 1.0, "the last tick of a window with later messages is the shortest");
    assert!((0..size - 2).all(|t| latest(t) == 1.0), "the rest are whole");
    // The middle has both ends cut, the same way.
    assert_eq!(reach(0, size, 50, 200), reach(size - 1, size, 50, 200));
    assert_eq!(reach(1, size, 50, 200), reach(size - 2, size, 50, 200));
    // Every message has its tick: no cut.
    for (count, size) in [(1, 1), (5, 5), (31, 31)] {
        assert!((0..size).all(|t| reach(t, size, 0, count) == 1.0), "{count} messages, {size} ticks");
    }
}

/// A window of two or three ticks, or a tick that is out of it, never makes a length that is not a share of a whole one.
#[test]
fn a_cut_length_is_always_a_share_of_a_whole_tick() {
    for (size, start, count) in [(0, 0, 0), (1, 0, 5), (2, 1, 9), (3, 3, 9), (3, 0, 3), (31, 0, 1000), (31, 969, 1000)] {
        for t in 0..size + 3 {
            let share = reach(t, size, start, count);
            assert!(share > 0.0 && share <= 1.0, "tick {t} of {size} from {start} in {count}: {share}");
        }
    }
    assert!(reach(usize::MAX, usize::MAX, usize::MAX, usize::MAX).is_finite());
}
