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
