//! What a turn of the wheel does to a pane: how many lines one event asks for (`[terminal] scroll_speed`, and Option held
//! down for more), and how the step of a notched wheel is spread over the next few frames (`[terminal] smooth_scroll`).
//! `TerminalView::scroll_wheel` calls these; they are plain arithmetic so that a test reads them on events.
//!
//! Tern has the same three (its `scroll_speed`, `smooth_scroll`, and Option on the wheel for faster scrollback). With
//! `smooth_scroll` a pane moves by the pixel (`view::smooth`: `pixels` is what an event asks for in points, and the steps of a
//! notched wheel glide); where it cannot (a folded block, a window asked for less motion) the steps of a notched wheel are
//! still eased in whole rows (`eases`, `ease_step`) and a trackpad stays direct.

use gpui_kit::ScrollDelta;
use std::time::Duration;

/// How many times more a wheel moves while Option is held: a notch (one line) becomes five, so a long history is crossed in a
/// few turns and a notch is still a step that the eye can follow.
pub const FAST: f32 = 5.0;

/// How long between two frames of an eased step: the history moves once for each.
pub const EASE_FRAME: Duration = Duration::from_millis(16);

/// The most lines that one wheel event asks for, whatever it says. A wheel that Windows is set to turn "one screen at a time" says `u32::MAX` lines for a notch
/// (`WHEEL_PAGESCROLL`), which the window's backend hands on as a number of lines, and the loops that send a program one wheel report or one arrow for each line would go round
/// four billion times for it. No hand and no setting asks for as many as this: 100 lines to a notch is the most that the system's own setting takes, and with Option held and the
/// largest speed that is 2 500.
pub const MOST_LINES: f32 = 10_000.0;

/// `value` held to `most` either way; what is no number asks for nothing, so that it is not what the view carries over from one event to the next.
fn held(value: f32, most: f32) -> f32 {
    if value.is_nan() { 0.0 } else { value.clamp(-most, most) }
}

/// What one wheel event asks for, in lines and the fractions of one that the view carries over to the next event: the
/// distance the event says (a notched wheel says lines, a trackpad says points, `cell_height` of them to a line) times
/// `speed` (`scroll_speed`, already held to its range by the config), and `FAST` times more with `fast`, held to `MOST_LINES`. A speed of 1
/// without Option is the distance itself, to the last bit, so that a pane that was never told otherwise scrolls as it always did.
pub fn lines(delta: ScrollDelta, cell_height: f32, speed: f32, fast: bool) -> f32 {
    let distance = match delta {
        ScrollDelta::Lines(by) => by.y,
        ScrollDelta::Pixels(by) => f32::from(by.y) / cell_height.max(1.0),
    };
    held(distance * speed * if fast { FAST } else { 1.0 }, MOST_LINES)
}

/// What one wheel event asks for in points, for a pane that scrolls by the pixel: a trackpad's points as they are, a notch as the
/// height of a row, each times `speed` and `FAST` with `fast` (the factors of `lines`, so that the two never disagree about how far
/// a turn goes), held to `MOST_LINES` rows. Positive is back into the history.
pub fn pixels(delta: ScrollDelta, cell_height: f32, speed: f32, fast: bool) -> f32 {
    let (factor, row) = (speed * if fast { FAST } else { 1.0 }, cell_height.max(1.0));
    held(
        match delta {
            ScrollDelta::Lines(by) => by.y * row * factor,
            ScrollDelta::Pixels(by) => f32::from(by.y) * factor,
        },
        MOST_LINES * row,
    )
}

/// Whether the step that an event asks for is eased: only a notched wheel's (a trackpad is the hand's own motion, and
/// easing it would make it lag behind the fingers), and only with `smooth_scroll` on.
pub fn eases(delta: ScrollDelta, smooth: bool) -> bool {
    smooth && matches!(delta, ScrollDelta::Lines(_))
}

/// How many of the `pending` lines of an eased step move in the next frame: a third of what is left, the nearest whole
/// line up, so that a step starts quick and ends gently, and never fewer than one so that it ends. The sign is
/// `pending`'s (positive is up into the history, as `Scroll::Delta` is), and nothing pending is nothing moved.
pub fn ease_step(pending: i32) -> i32 {
    let third = i32::try_from(pending.unsigned_abs().div_ceil(3)).unwrap_or(i32::MAX);
    pending.signum() * third.max(1)
}

/// How many lines a notch says when Windows is set to turn the wheel "one screen at a time" (`WHEEL_PAGESCROLL`): the setting itself, `u32::MAX`, which the backend of the
/// window multiplies by the notches of the event (a notch is 120 units of the wheel, and a wheel with a finer step says a part of one).
pub const SCREEN_NOTCH: f32 = u32::MAX as f32;

/// The most screens that one event asks for, whatever it says: a wheel that spins free says many notches in one event, and `MOST_LINES` is as many as a hand turns of a hundred lines each.
pub const MOST_SCREENS: f32 = 100.0;

/// What one wheel event asks for in screens: `Some` for a notched wheel that the system is set to turn one screen at a time, and `None` for every other event. Such an event says more lines than
/// `MOST_LINES`, which no hand and no setting says (the most that the system's own setting takes is 100 lines for a notch), and it is a screen for each notch it says, held to `MOST_SCREENS`.
/// Positive is towards the start of what is under the wheel, as `lines` and `pixels` are. A pane that moves by what a screen of it is (the Thread, its strip of ticks, a box in a card) takes
/// this and not the lines, which are four billion for a notch and a pane that goes by them goes to its end; a pane that held the lines to what it can use (`lines`, `pixels`) has no screen to go by.
/// A trackpad and a mouse that says its lines are none of this, and nothing that is no number is.
pub fn screens(delta: ScrollDelta) -> Option<f32> {
    let ScrollDelta::Lines(by) = delta else {
        return None;
    };
    if before() || by.y.is_nan() || by.y.abs() <= MOST_LINES {
        return None;
    }
    Some((by.y / SCREEN_NOTCH).clamp(-MOST_SCREENS, MOST_SCREENS))
}

#[cfg(test)]
thread_local! {
    /// Whether the test that runs on this thread holds `Before`.
    static BEFORE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether `screens` is held back, which only a test does (`Before`).
#[cfg(test)]
fn before() -> bool {
    BEFORE.with(std::cell::Cell::get)
}

/// Whether `screens` is held back: never, in the program.
#[cfg(not(test))]
const fn before() -> bool {
    false
}

/// While it is held, `screens` says nothing for every event, as if no pane had a page for a wheel that is set to one screen at a time. A window that is told a notch of such a wheel then does with the lines that it says what it did
/// before the page was made, and a test shows the fault that the page mends through the window's own path, and the page next to it. It is the test's thread that is held, and it is let go of where the test ends, well or not.
#[cfg(test)]
#[must_use = "the hold is let go of where this is dropped"]
pub struct Before;

#[cfg(test)]
impl Before {
    pub fn held() -> Before {
        BEFORE.with(|before| before.set(true));
        Before
    }
}

#[cfg(test)]
impl Drop for Before {
    fn drop(&mut self) {
        BEFORE.with(|before| before.set(false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, px};

    fn notches(by: f32) -> ScrollDelta {
        ScrollDelta::Lines(point(0.0, by))
    }

    fn points(by: f32) -> ScrollDelta {
        ScrollDelta::Pixels(point(px(0.0), px(by)))
    }

    #[test]
    fn a_speed_of_one_and_no_option_is_the_distance_itself_to_the_bit() {
        for by in [0.0, 1.0, -1.0, 3.0, 0.37, -2.5, 120.0] {
            assert_eq!(lines(notches(by), 17.0, 1.0, false).to_bits(), by.to_bits(), "{by} lines");
        }
        // A trackpad's points are lines by the height of a row, as they always were.
        assert_eq!(lines(points(34.0), 17.0, 1.0, false), 2.0);
        assert_eq!(lines(points(-8.5), 17.0, 1.0, false), -0.5);
        // A row that is told to be nothing is still a row of a point: no division by nothing.
        assert_eq!(lines(points(5.0), 0.0, 1.0, false), 5.0);
    }

    #[test]
    fn the_speed_is_a_factor_of_what_the_wheel_moves_for_a_notch_and_for_a_trackpad() {
        assert_eq!(lines(notches(2.0), 17.0, 2.0, false), 4.0);
        assert_eq!(lines(notches(-2.0), 17.0, 0.5, false), -1.0);
        assert_eq!(lines(points(34.0), 17.0, 3.0, false), 6.0);
        assert_eq!(lines(points(17.0), 17.0, 0.25, false), 0.25);
    }

    #[test]
    fn option_held_moves_five_times_as_much_and_meets_the_speed() {
        assert_eq!(lines(notches(1.0), 17.0, 1.0, true), FAST);
        assert_eq!(lines(notches(-1.0), 17.0, 1.0, true), -FAST);
        assert_eq!(lines(points(17.0), 17.0, 2.0, true), 2.0 * FAST);
        assert_eq!(FAST, 5.0);
    }

    #[test]
    fn points_are_what_an_event_asks_for_by_the_pixel_with_the_same_factors_as_lines() {
        // A trackpad's points are points, to the last bit, at a speed of 1.
        for by in [0.0, 1.0, -1.0, 3.5, -17.25, 400.0] {
            assert_eq!(pixels(points(by), 17.0, 1.0, false).to_bits(), by.to_bits(), "{by} points");
        }
        // A notch is a row of points.
        assert_eq!(pixels(notches(1.0), 17.0, 1.0, false), 17.0);
        assert_eq!(pixels(notches(-3.0), 17.0, 1.0, false), -51.0);
        assert_eq!(pixels(notches(2.0), 17.0, 2.0, true), 2.0 * 17.0 * 2.0 * FAST);
        // Whatever the event and the factors, it is the distance in lines times a row, give or take the last bit of a float.
        for delta in [notches(1.0), notches(-2.5), points(34.0), points(-8.5)] {
            for (speed, fast) in [(1.0, false), (0.25, false), (4.0, true), (5.0, false)] {
                let by_lines = lines(delta, 17.0, speed, fast) * 17.0;
                assert!((pixels(delta, 17.0, speed, fast) - by_lines).abs() < 1e-3, "{delta:?} at {speed}");
            }
        }
        // A row that is told to be nothing is still a row of a point.
        assert_eq!(pixels(notches(2.0), 0.0, 1.0, false), 2.0);
    }

    #[test]
    fn only_a_notched_wheel_is_eased_and_only_when_smooth_scroll_is_on() {
        assert!(eases(notches(3.0), true));
        assert!(!eases(notches(3.0), false));
        assert!(!eases(points(60.0), true), "a trackpad stays direct");
        assert!(!eases(points(60.0), false));
    }

    #[test]
    fn an_eased_step_is_a_third_of_what_is_left_at_least_one_and_ends() {
        assert_eq!(ease_step(0), 0);
        assert_eq!(ease_step(1), 1);
        assert_eq!(ease_step(2), 1);
        assert_eq!(ease_step(3), 1);
        assert_eq!(ease_step(4), 2);
        assert_eq!(ease_step(10), 4);
        assert_eq!(ease_step(-10), -4);
        assert_eq!(ease_step(-1), -1);
        // Whatever is pending, frame after frame it comes to nothing, never past it, and a long step takes few frames.
        for start in [-500, -25, -5, -1, 1, 2, 5, 25, 500, i32::MAX, i32::MIN + 1] {
            let (mut left, mut frames, mut moved) = (start as i64, 0, 0_i64);
            while left != 0 {
                let step = ease_step(left as i32) as i64;
                assert!(step != 0 && step.signum() == left.signum() && step.abs() <= left.abs(), "{start}: {step} of {left}");
                left -= step;
                moved += step;
                frames += 1;
                assert!(frames < 100, "{start} does not end");
            }
            assert_eq!(moved, start as i64, "{start} moved all of it");
        }
        let frames_for = |mut left: i32| {
            let mut frames = 0;
            while left != 0 {
                left -= ease_step(left);
                frames += 1;
            }
            frames
        };
        assert_eq!(frames_for(1), 1, "one row is one frame: there is nothing to ease");
        assert_eq!(frames_for(5), 4);
        assert!(frames_for(500) <= 20, "a long step is over in about a third of a second at 60 frames");
        assert_eq!(ease_step(i32::MIN), -715_827_883, "the farthest step does not overflow");
    }
}

#[cfg(test)]
mod page_scroll_tests;
