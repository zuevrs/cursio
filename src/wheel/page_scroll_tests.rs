//! A wheel that the system is set to turn "One screen at a time": where Windows says how many lines a notch is it says `WHEEL_PAGESCROLL`, which is `u32::MAX`, and the
//! backend of the window gives that on as it is, so one notch comes in as four billion lines. What an event asks for stays a number of lines (and of points) that a pane can use:
//! the loops that send a program one wheel report or one arrow for each of the lines, and the count of rows of the pixel's way, are made for a hand.

use super::*;
use gpui_kit::{point, px};

/// A notch of a wheel that is set to one screen at a time, as the backend of the window says it.
const PAGE: f32 = u32::MAX as f32;

fn notches(by: f32) -> ScrollDelta {
    ScrollDelta::Lines(point(0.0, by))
}

fn points(by: f32) -> ScrollDelta {
    ScrollDelta::Pixels(point(px(0.0), px(by)))
}

#[test]
fn a_notch_of_a_wheel_set_to_a_screen_at_a_time_asks_for_lines_that_a_pane_can_use() {
    for sign in [1.0_f32, -1.0] {
        for turned in [1.0_f32, 3.0] {
            for (speed, fast) in [(1.0, false), (0.25, false), (5.0, true)] {
                let delta = notches(sign * turned * PAGE);
                let asked = lines(delta, 17.0, speed, fast);
                assert!(asked.abs() <= 100_000.0, "{turned} notches at {speed}, option {fast}: {asked} lines");
                assert!(asked * sign > 0.0, "the way of the turn is kept: {asked}");
                let moved = pixels(delta, 17.0, speed, fast);
                assert!(moved.abs() <= 100_000.0 * 17.0, "{turned} notches at {speed}, option {fast}: {moved} points");
                assert!(moved * sign > 0.0, "the way of the turn is kept: {moved}");
            }
        }
    }
}

#[test]
fn points_that_are_beyond_any_hand_are_held_to_the_same_bound() {
    for sign in [1.0_f32, -1.0] {
        let delta = points(sign * 1.0e12);
        assert!(lines(delta, 17.0, 1.0, false).abs() <= 100_000.0);
        assert!(pixels(delta, 17.0, 1.0, false).abs() <= 100_000.0 * 17.0);
        assert!(lines(delta, 17.0, 1.0, false) * sign > 0.0);
    }
}

#[test]
fn what_a_hand_can_turn_is_not_cut() {
    // 100 lines for a notch is the most that the setting of the system takes; a wheel that spins free says many notches in one event; the speed and Option are factors on top.
    assert_eq!(lines(notches(100.0), 17.0, 1.0, false), 100.0);
    assert_eq!(lines(notches(-3_000.0), 17.0, 1.0, false), -3_000.0);
    assert_eq!(lines(notches(100.0), 17.0, 5.0, true), 2_500.0);
    assert_eq!(pixels(notches(-100.0), 17.0, 5.0, true), -2_500.0 * 17.0);
    assert_eq!(pixels(points(-3_400.0), 17.0, 1.0, false), -3_400.0);
}

#[test]
fn what_is_not_a_number_asks_for_nothing_and_what_is_past_the_floats_is_as_far_as_a_turn_goes() {
    // A number that is no number would stay in what the view carries over from one event to the next, and no turn of the wheel would move that pane again.
    for delta in [notches(f32::NAN), points(f32::NAN)] {
        assert_eq!(lines(delta, 17.0, 1.0, false), 0.0, "{delta:?}");
        assert_eq!(pixels(delta, 17.0, 1.0, false), 0.0, "{delta:?}");
    }
    assert_eq!(lines(notches(1.0), 17.0, f32::NAN, false), 0.0);
    assert_eq!(pixels(notches(1.0), 17.0, f32::NAN, true), 0.0);
    assert_eq!(lines(notches(f32::INFINITY), 17.0, 0.0, false), 0.0, "nothing times a turn that has no end is nothing");
    for by in [f32::INFINITY, f32::MAX] {
        let (up, down) = (lines(notches(by), 17.0, 5.0, true), lines(notches(-by), 17.0, 5.0, true));
        assert!(up.is_finite() && up > 0.0 && up <= 100_000.0, "{by}: {up}");
        assert!(down.is_finite() && (-100_000.0..0.0).contains(&down), "{by}: {down}");
        let moved = pixels(notches(by), 17.0, 5.0, true);
        assert!(moved.is_finite() && moved > 0.0 && moved <= 100_000.0 * 17.0, "{by}: {moved}");
    }
}

#[test]
fn a_notch_of_a_wheel_set_to_a_screen_at_a_time_is_a_screen_and_keeps_the_way_of_the_turn() {
    // A turn that takes the rows down (towards the start of what is under the wheel) has a delta that is more than nothing.
    assert_eq!(screens(notches(PAGE)), Some(1.0));
    assert_eq!(screens(notches(-PAGE)), Some(-1.0));
    // Three notches in one event, and the part of a notch that a wheel with a finer step says: 12 of the 120 units are a tenth.
    assert_eq!(screens(notches(3.0 * PAGE)), Some(3.0));
    let tenth = screens(notches(-PAGE * 12.0 / 120.0)).expect("a part of a notch of that wheel is a part of a screen");
    assert!((tenth + 0.1).abs() < 1.0e-6, "{tenth}");
    // The least that a wheel says is one unit of 120: it is still a screen, and a small one.
    let unit = screens(notches(PAGE / 120.0)).expect("one unit of the wheel is a screen too");
    assert!((unit - 1.0 / 120.0).abs() < 1.0e-6, "{unit}");
}

#[test]
fn what_a_hand_and_the_settings_can_say_is_lines_and_not_a_screen() {
    // 100 lines for a notch is the most that the system's own setting takes; a wheel that spins free says many notches in one event; `MOST_LINES` itself is still lines.
    for by in [0.1, 1.0, 3.0, 100.0, 2_500.0, MOST_LINES] {
        assert_eq!(screens(notches(by)), None, "{by}");
        assert_eq!(screens(notches(-by)), None, "{by}");
    }
    // A trackpad says points, however many, and what a wheel says sideways (or down with Shift, which the backend turns sideways) is no screen of the vertical way.
    for by in [30.0, 3_400.0, 1.0e12] {
        assert_eq!(screens(points(by)), None, "{by}");
        assert_eq!(screens(points(-by)), None, "{by}");
    }
    assert_eq!(screens(ScrollDelta::Lines(point(PAGE, 0.0))), None);
    assert_eq!(screens(ScrollDelta::Lines(point(-PAGE, 0.0))), None);
    // What is no number is nothing.
    assert_eq!(screens(notches(f32::NAN)), None);
}

#[test]
fn a_wheel_that_says_more_screens_than_any_wheel_turns_is_held_to_the_most_and_keeps_its_way() {
    for by in [f32::INFINITY, f32::MAX, 1.0e30] {
        assert_eq!(screens(notches(by)), Some(MOST_SCREENS), "{by}");
        assert_eq!(screens(notches(-by)), Some(-MOST_SCREENS), "{by}");
    }
    assert_eq!(screens(notches(PAGE * 250.0)), Some(MOST_SCREENS), "a wheel that spun free for 250 notches");
    assert_eq!(screens(notches(-PAGE * 40.0)), Some(-40.0), "and one that spun for 40 is not cut");
}

#[test]
fn a_test_that_holds_before_hears_every_event_as_lines_until_it_lets_go() {
    assert_eq!(screens(notches(PAGE)), Some(1.0));
    {
        let _before = Before::held();
        assert_eq!(screens(notches(PAGE)), None);
        assert_eq!(screens(notches(-3.0 * PAGE)), None);
    }
    assert_eq!(screens(notches(PAGE)), Some(1.0), "the hold is let go of where it is dropped");
}
