//! The card's time: when a frame is asked for, and which moment of the show is drawn.
//!
//! The card asks for a frame in two cases and no other. While the cells run (the card is open, the handle is at a level that is on, motion is
//! wanted (`widgets::moves`) and the window is in front) it asks at the pace that the level says (`gap_at`: about 30 a second at the top level, fewer
//! at the lower ones); and the short moves of a stop being chosen (the handle's glide, the name coming out of its blur, the press settling) ask at each
//! refresh of the display while they last, half a second at most. Anywhere else, at the stop that turns thinking off, at rest after the moves, with the
//! card shut, with motion off or with the window behind, NO frame is asked for: a card that nobody touches draws nothing at all.
//!
//! A frame is asked for by ONE callback at a time (`Pace`), so a frame that is drawn for another reason never makes a second chain: a timer sleeps most of the wait
//! (as the window's own throttled animations do: `with_max_fps`), and the last stretch is the window's next frame (`Window::on_next_frame`), which notifies the card and so
//! is drawn at a refresh of the display, never between two. The wait is a whole number of refreshes of a display of 60 hertz less four milliseconds (so that a refresh that
//! comes early is not skipped, which would make one frame of the run twice as long as the others), and the short moves take every refresh. A card that is dropped takes the
//! timer with it and is not notified by the one callback that is left. The card's clock is the executor's (`BackgroundExecutor::now`); in a scripted run that steps motion by
//! hand (`CURSIO_MOTION=step`) it is the motion clock that `tick` steps (`widgets::now`) and nothing is scheduled: each `tick` draws a frame.
//!
//! The moment of the show that is drawn is the clock of the cells (`ShowClock`): it runs at the pace of the level (`speed_at`) and holds where it is
//! while nothing is running, so that a level that changes changes the pace and never makes the cells jump.

use super::engine::STILL_T;
use crate::widgets;
use gpui_kit::{App, Context, Task, WeakEntity, Window};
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

/// The least time between two frames of a short move (the glide, the name coming out of its blur, the press settling): 12 ms is a good deal less than a
/// refresh of a display of 60 Hz (16.7 ms), so that a refresh that comes early, or the one before it late, by up to four milliseconds is not skipped (a
/// skipped one is a frame of 33 ms in the middle of a move), and more than the 8.3 ms of one of 120 Hz, which then gets every second refresh.
pub const GAP: Duration = Duration::from_millis(12);
/// How many frames a second the cells are drawn at the top level and at the lowest level that is on, before the machine's own pace (`widgets::Motion::paced`) is
/// taken: the eye takes no more from a strip of small cells, a frame of the whole window is not free, and what moves slowly needs fewer.
pub const FPS_TOP: f32 = 30.0;
pub const FPS_LEAST: f32 = 12.0;
/// The refresh of the display that the cells' pace is counted in: the wait between two frames is a whole number of refreshes of a display of 60 hertz, so that the
/// frames of a run come at an even distance on 60 and on 120 hertz alike.
const REFRESH_HZ: f32 = 60.0;
/// How much earlier than the refresh a frame may come, in seconds: the refresh that is a whole number of them after the last frame is then never skipped for being a
/// fraction of a millisecond early (a skipped one is a frame of the run that is twice as long as the others).
const EARLY: f32 = 0.004;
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

/// How fast the cells move at `strength` (0 off to 1 the top level), as a share of the pace of the show's own clock: the five levels of a track that has
/// an off stop go at 0.28, 0.41, 0.60, 0.82 and 1.08 (the owner's own run of the track, which this curve passes within a hundredth), a track of three levels
/// at 0.37, 0.67 and 1.08. Nothing moves at no strength.
pub fn speed_at(strength: f32) -> f32 {
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.0 { 0.0 } else { 0.18 + 0.4 * s + 0.5 * s * s }
}

/// The frames a second that the cells are asked for at `strength`, before the machine's own pace: the top level is drawn `FPS_TOP` times a second and the least that is on
/// about `FPS_LEAST`, along a curve that is flat at the bottom, since what moves slowly needs fewer frames to look as smooth; counted in whole refreshes (`gap_at`) the four
/// levels of a track with an off stop come out at 12, 15, 20 and 30 a second.
pub fn fps_at(strength: f32) -> f32 {
    let s = strength.clamp(0.0, 1.0);
    FPS_LEAST + (FPS_TOP - FPS_LEAST) * s * s
}

/// The least time between two frames of the cells at `strength` on this machine: the frames a second that `fps_at` says, as the shared pace of every loop that never
/// ends takes them (half on the battery, a quarter in Low Power Mode and where the system is hot), counted in whole refreshes of a display of 60 hertz (two at the
/// most often, so never more than 30 a second) and `EARLY` short of the last of them.
pub fn gap_at(strength: f32) -> Duration {
    let per_second = widgets::Motion::paced(fps_at(strength)).max(1.0);
    let refreshes = (REFRESH_HZ / per_second).round().max(2.0);
    Duration::from_secs_f32(refreshes / REFRESH_HZ - EARLY)
}

/// How long the clock of the cells runs before it begins again: two hours of the show's own time, so that the seconds that a figure's motion is worked out from stay
/// small enough for an `f32` to keep a thousandth of a second (a head that moves twenty cells a second would otherwise jitter by a cell after a day). Nobody has the
/// card open that long, and a jump after two hours is a jump nobody sees.
pub const WRAP: f64 = 7_200.0;
/// The most that the clock of the cells moves on at one frame, in seconds: a window that stalled for a second shows the cells where they were, not a second on.
const MOST_STEP: f64 = 0.25;

/// The moment of the show that the cells are drawn at. It begins at the still picture (`STILL_T`), runs at the pace that the strength of the level says while the
/// cells run, and holds where it is while they do not (the window is behind, the handle is at the off stop): the pace changes with the level and the time never
/// does, so a handle that is dragged from a level to another and back never makes the cells jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShowClock {
    /// The moment of the show, in seconds of its own time.
    t: f64,
    /// When the clock last moved on, while it runs: none while it holds.
    at: Option<Instant>,
}

impl Default for ShowClock {
    fn default() -> Self {
        ShowClock { t: f64::from(STILL_T), at: None }
    }
}

impl ShowClock {
    /// Moves the clock on to `now` at the pace of `strength` when the cells `run`, and holds it where it is when they do not; the moment to draw.
    pub fn tick(&mut self, run: bool, strength: f32, now: Instant) -> f32 {
        if !run {
            self.at = None;
            return self.t as f32;
        }
        if let Some(then) = self.at {
            let step = now.saturating_duration_since(then).as_secs_f64().min(MOST_STEP);
            self.t = (self.t + step * f64::from(speed_at(strength))) % WRAP;
        }
        self.at = Some(now);
        self.t as f32
    }

    /// The moment that the clock holds.
    #[cfg(test)]
    pub fn time(&self) -> f32 {
        self.t as f32
    }

    /// Whether the clock is running: it moved on at the last tick.
    #[cfg(test)]
    pub fn running(&self) -> bool {
        self.at.is_some()
    }
}

/// How long before the end of a wait the window's next frame takes over from the timer: the timer sleeps the rest, and a frame that is asked for this early finds the
/// refresh that it is to be drawn at.
const AWAKE: Duration = Duration::from_millis(10);

/// The one chain of callbacks that asks for the next frame.
#[derive(Default)]
pub struct Pace {
    /// Whether a callback is waiting (asleep or for the next frame), and the card's clock when the last frame went through: both are shared with the callback.
    waiting: Rc<Cell<bool>>,
    last: Rc<Cell<Option<Instant>>>,
    /// The timer that sleeps the first part of the wait: a card that is dropped takes it with it.
    sleeping: Option<Task<()>>,
}

impl Pace {
    /// Asks for the next frame when the card wants frames (`wanted`) and none is asked for already, at the first refresh that is `gap` after the last frame that was let
    /// through. A frame that is wanted no more is simply not asked for again: the chain ends by itself.
    pub fn ask<T: 'static>(&mut self, wanted: bool, gap: Duration, window: &mut Window, cx: &mut Context<T>) {
        // A run that steps motion by hand draws a frame at each step, and the display's refresh would be nobody's time there.
        if !wanted || self.waiting.get() || widgets::step_mode() {
            return;
        }
        self.waiting.set(true);
        let (waiting, last) = (self.waiting.clone(), self.last.clone());
        let spent = last.get().map_or(gap, |at| clock(cx).saturating_duration_since(at));
        let sleep = gap.saturating_sub(spent).saturating_sub(AWAKE);
        if sleep.is_zero() {
            return deliver(window, cx.weak_entity(), waiting, last, gap);
        }
        self.sleeping = Some(cx.spawn_in(window, async move |card, cx| {
            cx.background_executor().timer(sleep).await;
            cx.update(|window, _| deliver(window, card, waiting, last, gap)).ok();
        }));
    }
}

/// Notifies `card` at the next refresh of the display that is `gap` after the last one that did, and looks again at the one after that when this one is too soon.
fn deliver<T: 'static>(window: &Window, card: WeakEntity<T>, waiting: Rc<Cell<bool>>, last: Rc<Cell<Option<Instant>>>, gap: Duration) {
    window.on_next_frame(move |window, cx| {
        let now = clock(cx);
        if last.get().is_some_and(|at| now.saturating_duration_since(at) < gap) {
            return deliver(window, card, waiting, last, gap);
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
    fn the_five_levels_of_a_track_with_an_off_stop_go_at_the_pace_of_the_reference_and_nothing_moves_at_off() {
        for (strength, reference) in [(0.2, 0.28), (0.4, 0.41), (0.6, 0.60), (0.8, 0.82), (1.0, 1.08)] {
            let speed = speed_at(strength);
            assert!((speed - reference).abs() < 0.015, "at {strength} the cells go at {speed}, the reference's pace is {reference}");
        }
        assert_eq!(speed_at(0.0), 0.0, "nothing moves at the stop that turns thinking off");
        assert_eq!(speed_at(-1.0), 0.0);
        assert_eq!(speed_at(7.0), speed_at(1.0), "past the top is the top");
    }

    #[test]
    fn a_higher_level_is_faster_and_asks_for_more_frames_and_none_asks_for_more_than_thirty_a_second() {
        let (mut speed, mut fps) = (0.0, 0.0);
        for step in 1..=20 {
            let strength = step as f32 / 20.0;
            assert!(speed_at(strength) > speed, "the pace rises with the level at {strength}");
            assert!(fps_at(strength) > fps, "and so does the number of frames a second at {strength}");
            (speed, fps) = (speed_at(strength), fps_at(strength));
            assert!(fps_at(strength) <= FPS_TOP && fps_at(strength) >= FPS_LEAST);
        }
        assert_eq!(fps_at(1.0), FPS_TOP);
        const { assert!(FPS_TOP <= 30.0, "a loop that is seen asks for 30 frames a second at the most") };
    }

    #[test]
    fn the_wait_between_frames_is_a_whole_number_of_refreshes_of_sixty_hertz_less_four_milliseconds_and_never_asks_for_more_than_thirty_a_second() {
        let mut last = Duration::ZERO;
        for step in (1..=20).rev() {
            let strength = step as f32 / 20.0;
            let gap = gap_at(strength);
            let refreshes = (gap.as_secs_f32() + 0.004) * 60.0;
            assert!((refreshes - refreshes.round()).abs() < 1e-3 && refreshes.round() >= 2.0, "{gap:?} at {strength} is {refreshes} refreshes, a whole number from two");
            assert!(gap >= last, "a lower level waits longer: {gap:?} after {last:?}");
            last = gap;
        }
        assert_eq!(gap_at(1.0), Duration::from_secs_f32(2.0 / 60.0 - 0.004), "the top level is every second refresh, 30 a second");
        assert!(gap_at(1.0) > Duration::from_millis(28), "so that a display of 120 hertz is not given more than 30 either");
        assert!(Duration::from_millis(80) >= gap_at(0.0), "and the lowest is still a dozen frames a second");
        assert!(GAP < Duration::from_secs(1) / 60, "the short moves take every refresh of a display of sixty hertz, which is longer than the wait between two of them");
    }

    /// The clock moved from `from` to `to` milliseconds after `start` in frames of `step`, at `strength`: the moment it reaches.
    fn run(clock: &mut ShowClock, strength: f32, start: Instant, (from, to): (u64, u64), step: u64) -> f32 {
        let mut now = from;
        while now < to {
            now = (now + step).min(to);
            clock.tick(true, strength, start + ms(now));
        }
        clock.time()
    }

    #[test]
    fn the_clock_runs_at_the_pace_of_the_level_holds_where_it_is_when_nothing_runs_and_begins_at_the_still_picture() {
        let start = Instant::now();
        let mut clock = ShowClock::default();
        assert_eq!(clock.time(), STILL_T);
        assert_eq!(clock.tick(false, 1.0, start), STILL_T, "a clock that does not run stays at the still picture");
        assert!(!clock.running());
        assert_eq!(clock.tick(true, 1.0, start), STILL_T, "the first tick that runs does not move it");
        assert!(clock.running());
        let top = run(&mut clock, 1.0, start, (0, 1_000), 100);
        assert!((top - (STILL_T + speed_at(1.0))).abs() < 1e-3, "a second at the top level moves it by the top pace: {top}");
        let held = clock.tick(false, 1.0, start + ms(5_000));
        assert_eq!(held, top, "it holds where it is while the cells do not run");
        assert!(!clock.running());
        assert_eq!(clock.tick(true, 0.2, start + ms(9_000)), top, "and goes on from there when they run again, with no jump for the time that was held");
        let low = run(&mut clock, 0.2, start, (9_000, 10_000), 100);
        assert!((low - (top + speed_at(0.2))).abs() < 1e-3, "a second at a low level moves it by the low pace: {low}");
    }

    #[test]
    fn a_change_of_level_changes_the_pace_and_the_moment_never_jumps_and_a_stall_does_not_throw_the_cells_ahead() {
        let start = Instant::now();
        let mut clock = ShowClock::default();
        clock.tick(true, 1.0, start);
        let mut last = clock.time();
        for step in 1..=200 {
            // A handle that is dragged down and up again, a frame each 30 ms.
            let strength = ((step as f32 / 20.0).sin() * 0.5 + 0.5).max(0.01);
            let now = clock.tick(true, strength, start + ms(30 * step));
            assert!(now >= last, "the moment only goes on");
            assert!(now - last <= speed_at(1.0) * 0.03 + 1e-4, "no step is more than a frame of the fastest pace: {last} then {now}");
            last = now;
        }
        let before = clock.time();
        let after = clock.tick(true, 1.0, start + ms(30 * 200) + Duration::from_secs(600));
        assert!(after - before <= 0.25 * speed_at(1.0) + 1e-4, "a window that stalled for ten minutes moves the cells by a quarter of a second at most");
    }

    #[test]
    fn the_clock_of_the_cells_begins_again_after_two_hours_so_that_its_seconds_stay_small() {
        let start = Instant::now();
        let mut clock = ShowClock { t: WRAP - 0.1, at: Some(start) };
        let after = clock.tick(true, 1.0, start + ms(200));
        assert!(after < 1.0, "past two hours the moment is small again: {after}");
        const { assert!(WRAP < 16_777.0, "an f32 keeps a thousandth of a second in the whole of the wrap") };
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
