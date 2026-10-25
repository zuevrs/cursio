//! The card's time: when a frame is asked for, and which moment of the show is drawn.
//!
//! The card asks for a frame in two cases and no other. The show of the top stop is a frame every `1 / engine::TICKS_A_SECOND` of a second
//! while the card is open, the handle is at the top stop and motion is wanted (`widgets::moves`); and the short moves of a stop being chosen
//! (the handle's glide and the letters of the name coming in) are a frame every `FRAME` while they last, a third of a second at most. Anywhere
//! else, at a lower stop, at rest after the moves, with the card shut or with motion off, NO frame is asked for: a card that nobody touches
//! draws nothing at all.
//!
//! A frame is asked for by ONE task that sleeps until the next change and is set again by the frame it asked for (`Asks`), so a frame that is
//! drawn for another reason sets the same task and never a second one, and a card that is dropped takes its task with it. The card's clock is
//! the executor's (`BackgroundExecutor::now`), the one that the task's timer sleeps by; in a scripted run that steps motion by hand
//! (`CURSIO_MOTION=step`) it is the motion clock that `tick` steps (`widgets::now`) and no task is made: each `tick` draws a frame.

use super::engine::TICKS_A_SECOND;
use crate::widgets;
use gpui_kit::{App, Context, Task};
use std::time::{Duration, Instant};

#[cfg(test)]
thread_local! {
    /// How many frames `Asks` has asked for on this thread (a window test is one thread): each timer that goes off is one. A timer that is made
    /// and called off before it goes off asked for nothing, and the clock of a test that is stepped makes some of those on its way.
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

/// The tick of the show that is drawn where it does not move (motion off, a script that does not step it): the moment of each show that
/// reads best as a picture, not the first, which is a track nearly dark.
pub const STILL_TICK: u32 = 24;

/// The gap between two frames of a move that lasts: a sixtieth of a second.
pub const FRAME: Duration = Duration::from_millis(16);
/// How long the handle takes to glide from one stop to another.
pub const GLIDE: Duration = Duration::from_millis(140);
/// How long a letter of the name takes to come in, and how much later than the one before it each starts.
pub const LETTER: Duration = Duration::from_millis(260);
pub const STAGGER: Duration = Duration::from_millis(24);

/// The glide's curve: fast at first and slowing into the stop, 0 to 1.
pub fn ease_out(t: f32) -> f32 {
    let left = 1.0 - t.clamp(0.0, 1.0);
    1.0 - left * left * left
}

/// Where the handle is, `elapsed` after it set out from `from` for `to` (both places of the track, 0 to 1).
pub fn glided(from: f32, to: f32, elapsed: Duration) -> f32 {
    from + (to - from) * ease_out(elapsed.as_secs_f32() / GLIDE.as_secs_f32())
}

/// How far the `index`th letter of a name has come in, `elapsed` after the name changed: 0 is not there and 1 is as written.
pub fn letter_in(index: usize, elapsed: Duration) -> f32 {
    let started = STAGGER * index as u32;
    let sinced = elapsed.saturating_sub(started).as_secs_f32();
    ease_out(sinced / LETTER.as_secs_f32())
}

/// How long a name of `letters` letters takes to come in whole.
pub fn name_takes(letters: usize) -> Duration {
    STAGGER * letters.saturating_sub(1) as u32 + LETTER
}

/// What one frame of the show is and what asks for the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    /// The tick of the show that is drawn: the tick of its clock while it moves, `STILL_TICK` where it stands still.
    pub tick: u32,
    /// How long until the next frame is asked for, from now; none when the card asks for nothing more.
    pub wait: Option<Duration>,
}

/// The tick that `since` after the show began falls in.
pub fn tick_of(since: Duration) -> u32 {
    (since.as_secs_f64() * f64::from(TICKS_A_SECOND) + 0.02).floor() as u32
}

/// The beat `since` after the handle came to the top stop (`running`: the show moves, so the handle is at the top, the card is open and motion
/// is wanted), with `moving` the short moves of a choice still on.
pub fn beat(running: bool, since: Duration, moving: bool) -> Beat {
    let (tick, show) = if running {
        let tick = tick_of(since);
        let next = Duration::from_secs_f64(f64::from(tick + 1) / f64::from(TICKS_A_SECOND));
        (tick, Some(next.saturating_sub(since).max(Duration::from_millis(1))))
    } else {
        (STILL_TICK, None)
    };
    let wait = match (show, moving.then_some(FRAME)) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    Beat { tick, wait }
}

/// The one task that asks for the next frame.
#[derive(Default)]
pub struct Asks {
    /// The time of the executor's clock that the task is asleep until, and the task: dropping it is how it is called off.
    asleep: Option<(Instant, Task<()>)>,
}

impl Asks {
    /// Asks for a frame `wait` from `now`, or for none when there is no wait. The same time as the task already has leaves it alone.
    pub fn set<T: 'static>(&mut self, now: Instant, wait: Option<Duration>, cx: &mut Context<T>) {
        let Some(wait) = wait else {
            self.asleep = None;
            return;
        };
        // A run that steps motion by hand draws a frame at each step, and a timer of the wall clock would be nobody's time there.
        if widgets::step_mode() {
            return;
        }
        let due = now + wait;
        if self.asleep.as_ref().is_some_and(|(at, _)| *at == due) {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            #[cfg(test)]
            FRAMES.with(|asked| asked.set(asked.get() + 1));
            let _ = this.update(cx, |_, cx| cx.notify());
        });
        self.asleep = Some((due, task));
    }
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
            assert_eq!(beat(false, ms(since), false), Beat { tick: STILL_TICK, wait: None }, "{since} ms after the handle came");
        }
    }

    #[test]
    fn a_show_that_moves_asks_for_the_next_tick_and_the_waits_add_up_to_whole_ticks() {
        let mut since = Duration::ZERO;
        let mut frames = 0;
        while since < Duration::from_secs(3) {
            let now = beat(true, since, false);
            let wait = now.wait.expect("a show that moves asks for the next frame");
            assert!(wait <= ms(1_000) / TICKS_A_SECOND + ms(1), "{wait:?} is no more than a tick");
            assert_eq!(now.tick, tick_of(since));
            since += wait;
            frames += 1;
        }
        // 3 s at 12 ticks a second is 36 frames, give or take the one the loop ends on.
        assert!((35..=38).contains(&frames), "{frames} frames in 3 s");
    }

    #[test]
    fn a_frame_between_two_ticks_is_the_tick_it_is_in_and_asks_for_the_same_next_tick() {
        let tick = ms(1_000) / TICKS_A_SECOND;
        for k in 0..60_u32 {
            let start = tick * k;
            let first = beat(true, start, false);
            assert_eq!(first.tick, k, "tick {k} at its start");
            for part in [10, 30, 50, 70, 90] {
                let later = start + tick * part / 100;
                let seen = beat(true, later, false);
                assert_eq!(seen.tick, k, "{part}% through tick {k}");
                let (a, b) = (later + seen.wait.unwrap(), start + first.wait.unwrap());
                assert!(a.abs_diff(b) < Duration::from_micros(5), "{part}% through tick {k}: the same moment of the next tick ({a:?} and {b:?})");
            }
        }
    }

    #[test]
    fn the_short_moves_of_a_choice_ask_for_a_frame_each_sixtieth_and_no_more_than_the_show_does() {
        assert_eq!(beat(false, Duration::ZERO, true).wait, Some(FRAME), "a glide at a lower stop");
        let both = beat(true, Duration::ZERO, true).wait.unwrap();
        assert_eq!(both, FRAME, "the glide is the nearer ask");
        let near = beat(true, ms(80), true).wait.unwrap();
        assert!(near <= FRAME, "{near:?}");
        let tick = ms(1_000) / TICKS_A_SECOND;
        let tick_wait = beat(true, tick - ms(5), true).wait.unwrap();
        assert!(tick_wait <= ms(6), "the show's tick that is nearer than a frame is the ask: {tick_wait:?}");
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

    #[test]
    fn the_letters_of_a_name_come_in_one_after_another_and_the_whole_name_is_there_when_it_says() {
        assert_eq!(letter_in(0, Duration::ZERO), 0.0);
        for index in 0..8 {
            let first = letter_in(index, ms(100));
            let next = letter_in(index + 1, ms(100));
            assert!(first >= next, "letter {index} is further than the one after it");
        }
        for letters in [1_usize, 5, 12] {
            let done = name_takes(letters);
            for index in 0..letters {
                assert_eq!(letter_in(index, done), 1.0, "letter {index} of {letters} is there at {done:?}");
            }
        }
        assert!(name_takes(12) < ms(600), "a long name is whole in well under a second");
    }
}
