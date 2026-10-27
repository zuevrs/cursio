//! The card's time: when a frame is asked for, and which moment of the show is drawn.
//!
//! The card asks for a frame in two cases and no other. While the show of the top stop runs (the card is open, the handle is at the top stop,
//! motion is wanted (`widgets::moves`) and the window is in front) it asks for a frame at each refresh of the display; and the short moves of a
//! stop being chosen (the handle's glide and the name coming out of its blur) ask the same while they last, a third of a second at most.
//! Anywhere else, at a lower stop, at rest after the moves, with the card shut, with motion off or with the window behind, NO frame is asked
//! for: a card that nobody touches draws nothing at all.
//!
//! A frame is asked for as the window's own animations ask (`Window::request_animation_frame`): a callback for the next frame that notifies the
//! card, whose paint asks again (`Pace`). There is ONE such callback at a time, so a frame that is drawn for another reason never makes a
//! second chain, and it lets no more than 83 frames a second through (one each `GAP`): a display of 60 Hz gives a frame at each refresh, one of
//! 120 Hz gives every second refresh (the eye takes no more from a strip of cells, and a frame of the whole window is not free). A card that is dropped is
//! not notified by the one callback that is left. The card's clock is the executor's (`BackgroundExecutor::now`); in a scripted run that steps
//! motion by hand (`CURSIO_MOTION=step`) it is the motion clock that `tick` steps (`widgets::now`) and no callback is made: each `tick`
//! draws a frame.

use super::engine::STILL_T;
use crate::widgets;
use gpui_kit::{App, Context, WeakEntity, Window};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[cfg(test)]
thread_local! {
    /// How many frames the cards of this thread have asked for (a window test is one thread): each callback that notifies a card that is
    /// still there is one. A callback that finds its card gone asked for nothing.
    static FRAMES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// How many frames the cards of this thread have asked for in all: a test reads it before and after a span of time.
#[cfg(test)]
pub fn frames_asked() -> u32 {
    FRAMES.with(std::cell::Cell::get)
}

/// What time it is for the card: the executor's clock, and in a run that steps motion by hand the motion clock.
pub fn clock(cx: &App) -> Instant {
    if widgets::step_mode() { widgets::now() } else { cx.background_executor().now() }
}

/// The least time between two frames that the card asks for: 12 ms is a good deal less than a refresh of a display of 60 Hz (16.7 ms), so that a
/// refresh that comes early, or the one before it late, by up to four milliseconds is not skipped (a skipped one is a frame of 33 ms in the middle of a
/// burst; at 15 ms a lateness of 1.7 ms was enough), and more than the 8.3 ms of one of 120 Hz, which then gets every second refresh.
/// (`build73_effort_signatures`, t4: it was 15 ms; the wait is for the display's refresh and never for a timer, so nothing else needed mending.)
pub const GAP: Duration = Duration::from_millis(12);
/// How long the handle takes to glide from one stop to another.
pub const GLIDE: Duration = Duration::from_millis(140);
/// The glide's curve: fast at first and slowing into the stop, 0 to 1.
pub fn ease_out(t: f32) -> f32 {
    let left = 1.0 - t.clamp(0.0, 1.0);
    1.0 - left * left * left
}

/// Where the handle is, `elapsed` after it set out from `from` for `to` (both places of the track, 0 to 1).
pub fn glided(from: f32, to: f32, elapsed: Duration) -> f32 {
    from + (to - from) * ease_out(elapsed.as_secs_f32() / GLIDE.as_secs_f32())
}

/// What one frame of the show is and whether it asks for the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    /// The moment of the show that is drawn, in seconds since the handle came to the top stop: the card's clock while the show moves, `STILL_T`
    /// where it stands still.
    pub t: f32,
    /// Whether the card asks the display for the next frame.
    pub frames: bool,
}

/// How long the show's clock runs before it begins again: two hours, so that the seconds that a figure's motion is worked out from stay small
/// enough for an `f32` to keep a thousandth of a second (a head that moves twenty cells a second would otherwise jitter by a cell after a day).
/// Nobody has the card open at the top stop that long, and a jump after two hours is a jump nobody sees.
pub const WRAP: f64 = 7_200.0;

/// The beat `since` after the handle came to the top stop (`running`: the show moves, so the handle is at the top, the card is open, motion
/// is wanted and the window is in front), with `moving` the short moves of a choice still on.
pub fn beat(running: bool, since: Duration, moving: bool) -> Beat {
    Beat { t: if running { (since.as_secs_f64() % WRAP) as f32 } else { STILL_T }, frames: running || moving }
}

/// The one chain of callbacks that asks for the next frame.
#[derive(Default)]
pub struct Pace {
    /// Whether a callback is waiting for the next frame, and the card's clock when the last one went off: both are shared with the callback.
    waiting: Rc<Cell<bool>>,
    last: Rc<Cell<Option<Instant>>>,
}

impl Pace {
    /// Asks for the next frame when the card wants frames (`wanted`) and none is asked for already. A frame that is wanted no more is simply
    /// not asked for again: the chain ends by itself.
    pub fn ask<T: 'static>(&self, wanted: bool, window: &mut Window, cx: &mut Context<T>) {
        // A run that steps motion by hand draws a frame at each step, and the display's refresh would be nobody's time there.
        if !wanted || self.waiting.get() || widgets::step_mode() {
            return;
        }
        self.waiting.set(true);
        deliver(window, cx.weak_entity(), self.waiting.clone(), self.last.clone());
    }
}

/// Notifies `card` at the next refresh of the display that is `GAP` after the last one that did, and looks again at the one after that when this
/// one is too soon.
fn deliver<T: 'static>(window: &Window, card: WeakEntity<T>, waiting: Rc<Cell<bool>>, last: Rc<Cell<Option<Instant>>>) {
    window.on_next_frame(move |window, cx| {
        let now = clock(cx);
        if last.get().is_some_and(|at| now.saturating_duration_since(at) < GAP) {
            return deliver(window, card, waiting, last);
        }
        last.set(Some(now));
        waiting.set(false);
        let _ = card.update(cx, |_, cx| {
            #[cfg(test)]
            FRAMES.with(|asked| asked.set(asked.get() + 1));
            cx.notify();
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_show_that_may_not_move_is_one_still_frame_and_asks_for_nothing() {
        for since in [0, 400, 5_000] {
            assert_eq!(beat(false, ms(since), false), Beat { t: STILL_T, frames: false }, "{since} ms after the handle came");
        }
    }

    #[test]
    fn a_show_that_moves_is_drawn_at_the_time_since_the_handle_came_and_asks_for_the_next_frame() {
        for since in [0, 16, 400, 5_000, 3_600_000] {
            let now = beat(true, ms(since), false);
            assert_eq!(now.t, ms(since).as_secs_f32(), "{since} ms after the handle came");
            assert!(now.frames, "a show that moves asks for the next frame");
        }
    }

    #[test]
    fn a_display_of_sixty_hertz_is_given_every_refresh_even_when_one_is_four_milliseconds_off_and_one_of_a_hundred_and_twenty_every_second() {
        let refresh_60 = 1_000.0 / 60.0;
        let refresh_120 = 1_000.0 / 120.0;
        let gap = GAP.as_secs_f32() * 1_000.0;
        assert!(gap <= refresh_60 - 4.0, "a gap of {gap} ms leaves less than 4 ms of room under a refresh of {refresh_60:.1} ms");
        assert!(gap > refresh_120 + 3.0, "a gap of {gap} ms leaves less than 3 ms of room over a refresh of {refresh_120:.1} ms, so a late one would be let through");
    }

    #[test]
    fn the_clock_of_the_show_begins_again_after_two_hours_so_that_its_seconds_stay_small() {
        let wrap = Duration::from_secs_f64(WRAP);
        assert_eq!(beat(true, wrap, false).t, 0.0);
        assert!((beat(true, wrap + ms(2_500), false).t - 2.5).abs() < 1e-3);
        assert!((beat(true, wrap * 12 + ms(40), false).t - 0.04).abs() < 1e-3, "a day and a bit after");
        assert!(beat(true, wrap - ms(1), false).t > 7_199.99);
    }

    #[test]
    fn the_short_moves_of_a_choice_ask_for_frames_while_they_last_and_draw_the_still_show_at_a_lower_stop() {
        assert_eq!(beat(false, Duration::ZERO, true), Beat { t: STILL_T, frames: true }, "a glide at a lower stop asks, and no show is in it");
        assert!(beat(true, ms(80), true).frames, "a glide at the top stop asks as the show does");
    }

    #[test]
    fn the_glide_goes_from_where_it_was_to_where_it_is_going_and_slows_into_it() {
        assert_eq!(glided(0.25, 0.75, Duration::ZERO), 0.25);
        assert_eq!(glided(0.25, 0.75, GLIDE), 0.75);
        assert_eq!(glided(0.25, 0.75, GLIDE * 3), 0.75, "past its end it stays");
        let half = glided(0.0, 1.0, GLIDE / 2);
        assert!(half > 0.5, "an ease-out is further than the middle at the middle of the time: {half}");
        let mut last = 0.0;
        for step in 0..=14 {
            let place = glided(0.0, 1.0, ms(step * 10));
            assert!(place >= last, "it never goes back");
            last = place;
        }
    }
}
