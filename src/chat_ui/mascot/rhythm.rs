//! The creature's rhythm: when it moves, when it stands still, and when the window is asked for a frame.
//!
//! The picture of a moment is the engine's (`engine::state_at`); this file decides WHICH moment is shown and what asks for the next frame. The
//! creature moves only while the window is the one in front, this pane has the keyboard and motion is allowed (`widgets::moves`), and it rests
//! after `REST_AFTER` seconds in which nothing was typed, moved over the pane or scrolled in it. A frame is asked for by ONE task that sleeps
//! until the engine's next change and is set again by the frame it asked for: while the creature rests, or is not drawn, no task is asleep and
//! nothing asks for anything, so a window that nobody touches draws nothing at all. Its eyes do not follow what is typed; the input only keeps
//! it awake.
//!
//! The creature's clock is the executor's (`BackgroundExecutor::now`), the same clock that the task's timer sleeps by, so a frame that a task
//! asked for never reads a time before the one that the task was set for (two clocks, one for the sleep and one for the reading, would make a
//! task wake a hair early and ask again). In a test it is the executor's virtual clock, which a test steps by hand. In a scripted run that steps
//! motion by hand (`CURSIO_MOTION=step`) it is the motion clock that `tick` steps (`widgets::now`) and no task is made: each `tick` draws a frame.
//!
//! The pointer and the wheel are heard by listeners that the layer puts up in each frame. The keys are NOT: a key listener sits on the dispatch
//! node of the element that puts it up, and only the nodes between the root and the focused field are asked, so the listener of a canvas that
//! is a sibling of the field would never hear a key. The keys come through the app's keystroke observer instead, which is told of every key of
//! the window, one that runs an action (an arrow, Backspace, Enter, a command key) as well as one that is typed, and the creature keeps it only
//! while it is on the screen.

use super::engine::{self, REST_CORNER, State};
use crate::chat_ui::ChatView;
use crate::layout::Rect;
use crate::widgets;
use gpui_kit::{App, Bounds, Context, MouseMoveEvent, Pixels, ScrollEvent, Subscription, Task, WeakEntity, Window};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What time it is for the creature: the executor's clock, the one that the task's timer sleeps by (see the top of this file). In a run that steps
/// motion by hand (`CURSIO_MOTION=step`) it is the motion clock that `tick` steps instead, which is what lets a script live a minute of the
/// creature's life in a few steps and take a picture of any moment of it: the wall clock of such a run is nobody's time.
fn clock(cx: &App) -> Instant {
    if widgets::step_mode() { widgets::now() } else { cx.background_executor().now() }
}

/// How long the creature goes on after the last input, in seconds: the study's 20. Then it is drawn once at rest and the window is asked for
/// nothing more until the next input.
pub const REST_AFTER: f32 = 20.0;

/// How long the creature takes to go out when the room stops wanting it (the first message, a sheet over the pane): the table's 150 ms
/// (`design::motion::NORMAL`), where it used to be gone in the frame that the room ended in (F06 of the study of the Thread's feel). The glide of the field
/// itself, which the first message also moves, is not part of it.
pub const GOES_OUT: Duration = crate::design::motion::NORMAL;

/// Where the creature stood and how it was posed in the last frame that drew it: what it goes out in (`Mascot::leaving`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub at: Rect,
    pub state: State,
}

/// What the creature does in one frame, and what asks for the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    /// What is drawn.
    pub state: State,
    pub next: Next,
}

/// What asks for the frame after this one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    /// A frame at this time of the creature's clock, in seconds.
    At(f32),
    /// Nothing, until the person types, moves the pointer over the pane or scrolls in it: the quiet of `REST_AFTER` has come.
    OnInput,
    /// Nothing: it may not move now (motion is off, the window is not in front, or the pane has not the keyboard). What lets it move again is a
    /// frame of the window's own, which asks again.
    Nothing,
}

/// How much of a tick a moment may be short of it and still be that tick's: the clock reads a hair under the time that a task was set for (the
/// rounding of an `f32`, the timer that wakes a hair early), and a frame that is for that tick must not be drawn as the one before it.
const TICK_SLACK: f64 = 0.02;

/// The time of the tick that `seconds` falls in, on the creature's clock. The creature is drawn at ticks (`engine::TICKS_A_SECOND`), so a frame
/// that the window draws for another reason, between two of them, shows the picture of the tick it is in and not one of its own, and asks for
/// the same next change from anywhere in the tick (`engine::next_change` counts from the exact time it is given, and from two moments of one tick
/// it can name two different ticks, which would make a frame set the task again and again).
pub fn tick_of(seconds: f32) -> f32 {
    let ticks = f64::from(engine::TICKS_A_SECOND);
    (((f64::from(seconds) * ticks + TICK_SLACK).floor()) / ticks) as f32
}

/// The beat at `seconds` of the creature's clock, when the last input was at `last_input` on the same clock and the creature may move (`moving`).
/// `seed` is the pane's, so that two panes do not blink together.
pub fn beat(moving: bool, seconds: f32, last_input: f32, seed: u64) -> Beat {
    if !moving {
        return Beat { state: REST_CORNER, next: Next::Nothing };
    }
    let rest_at = last_input + REST_AFTER;
    if seconds >= rest_at {
        return Beat { state: REST_CORNER, next: Next::OnInput };
    }
    let tick = tick_of(seconds);
    // The rest is a change too: the frame at its time is the one that draws it.
    let at = engine::next_change(tick, seed).map_or(rest_at, |change| change.min(rest_at));
    Beat { state: engine::state_at(tick, seed), next: Next::At(at) }
}

/// What the pane heard, shared with the listeners that the layer puts up in each frame (they live one frame and the pane's life is longer).
pub struct Heard {
    /// When the last input was, on the executor's clock; none until the creature has come on the screen (it comes awake, so that is its first).
    last: Cell<Option<Instant>>,
    /// Whether the creature rests for the quiet and an input must ask for a frame to wake it.
    wake_on_input: Cell<bool>,
    /// Whether the last frame drew the creature: a wake that finds it hidden asks for nothing.
    drawn: Cell<bool>,
    /// The look of the creature in the last frame that drew it, until the frame that takes the room from it uses it to go out in (`Mascot::frame`).
    seen: Cell<Option<Seen>>,
    /// How many inputs were heard, for the tests that say which of them were.
    #[cfg(test)]
    count: Cell<u32>,
}

impl Default for Heard {
    fn default() -> Self {
        Heard {
            last: Cell::new(None),
            wake_on_input: Cell::new(false),
            drawn: Cell::new(false),
            seen: Cell::new(None),
            #[cfg(test)]
            count: Cell::new(0),
        }
    }
}

impl Heard {
    /// Told by the layer's painter what this frame drew of the creature: where it stood and how, or none where it drew nothing.
    pub fn set_seen(&self, seen: Option<Seen>) {
        self.drawn.set(seen.is_some());
        self.seen.set(seen);
    }

    /// One input came, `now` by the executor's clock: the creature has another `REST_AFTER` seconds. True when it was resting, and so the pane
    /// must be asked for a frame.
    fn input(&self, now: Instant) -> bool {
        #[cfg(test)]
        self.count.set(self.count.get() + 1);
        self.last.set(Some(now));
        self.wake_on_input.replace(false)
    }
}

/// Whether the keyboard is in this pane: in the Thread's own focus or in one of its tab stops.
pub fn keyboard_is_here(view: &ChatView, window: &Window, cx: &App) -> bool {
    view.focus.contains_focused(window, cx) || view.stops.borrow().values().any(|stop| stop.is_focused(window))
}

/// What counts as input that the layer hears, for the frame that is drawn: the pointer moved over the pane, a scroll over it. Each is heard
/// before anything below it can stop it, and neither asks for a frame unless the creature is at rest. (The keys are `Mascot::frame`'s.)
pub fn listen(window: &mut Window, pane: Bounds<Pixels>, heard: &Rc<Heard>, view: &WeakEntity<ChatView>) {
    let (moved, moved_view) = (heard.clone(), view.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase.capture() && pane.contains(&event.position) && moved.input(clock(cx)) {
            let _ = moved_view.update(cx, |_, cx| cx.notify());
        }
    });
    let (scrolled, scrolled_view) = (heard.clone(), view.clone());
    window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
        if phase.capture() && pane.contains(&event.position) && scrolled.input(clock(cx)) {
            let _ = scrolled_view.update(cx, |_, cx| cx.notify());
        }
    });
}

/// The creature's life in one Thread: what it has heard, when it came on the screen, and the task that is asleep until its next change.
#[derive(Default)]
pub struct Mascot {
    heard: Rc<Heard>,
    /// When the creature came on the screen, which is time 0 of its clock; none while it is not on the screen.
    born: Option<Instant>,
    /// The time of its clock that the task is asleep until, and the task: dropping it is how it is called off.
    asleep: Option<(f32, Task<()>)>,
    /// The ear for the window's keys, kept while the creature is on the screen.
    keys: Option<Subscription>,
    /// When the creature began to go out, on its clock, and the look it goes out in; none while it stands or is gone.
    leaving: Option<(Instant, Seen)>,
}

impl Mascot {
    /// What the listeners of the layer share with this.
    pub fn heard(&self) -> Rc<Heard> {
        self.heard.clone()
    }

    /// The state to draw in this frame, and (as a side effect) the one task that will ask for the next. `on` is whether the room wants the
    /// creature at all; `key_pane` whether the window is in front and this pane has the keyboard; `seed` the pane's.
    pub fn frame(&mut self, on: bool, key_pane: bool, seed: u64, cx: &mut Context<ChatView>) -> State {
        if !on {
            // A creature that stood in the corner in the last frame that drew it goes out over `GOES_OUT`, in the look that it had then: the frame that takes the room from
            // it begins that, where motion is wanted (with none it is gone at once, as it was). Its life ends in this frame all the same: no task, no ear, no wake.
            if self.leaving.is_none() {
                self.leaving = self.heard.seen.take().filter(|_| widgets::moves()).map(|seen| (clock(cx), seen));
            }
            self.heard.seen.set(None);
            self.born = None;
            self.asleep = None;
            self.keys = None;
            self.heard.wake_on_input.set(false);
            self.heard.drawn.set(false);
            return REST_CORNER;
        }
        self.leaving = None;
        if self.keys.is_none() {
            let heard = self.heard.clone();
            self.keys = Some(cx.observe_keystrokes(move |this, _, window, cx| {
                if keyboard_is_here(this, window, cx) && heard.input(clock(cx)) {
                    cx.notify();
                }
            }));
        }
        let now = clock(cx);
        let born = match self.born {
            Some(born) => born,
            None => {
                // A creature that comes onto the screen is awake: the time it came is the first input.
                self.born = Some(now);
                self.heard.last.set(Some(now));
                now
            }
        };
        let since = |from: Instant, to: Instant| to.saturating_duration_since(from).as_secs_f32();
        let seconds = since(born, now);
        let last_input = since(born, self.heard.last.get().unwrap_or(born));
        let beat = beat(widgets::moves() && key_pane, seconds, last_input, seed);
        self.heard.wake_on_input.set(beat.next == Next::OnInput);
        match beat.next {
            Next::At(at) => {
                if self.asleep.as_ref().map(|(due, _)| *due) != Some(at) {
                    self.sleep_until(at, seconds, cx);
                }
            }
            Next::OnInput | Next::Nothing => self.asleep = None,
        }
        beat.state
    }

    /// The creature that is going out and how far it is gone (0.0 as it begins, up to but not including 1.0), in the frame at the creature's clock: none when none is.
    /// When `GOES_OUT` has gone it is over and stays so.
    pub fn leaving(&mut self, cx: &App) -> Option<(Seen, f32)> {
        let (began, seen) = self.leaving?;
        let gone = clock(cx).saturating_duration_since(began).as_secs_f32() / GOES_OUT.as_secs_f32();
        if gone >= 1.0 {
            self.leaving = None;
            return None;
        }
        Some((seen, gone))
    }

    /// Sets the one task: it sleeps `at - seconds`, and then asks for a frame, if the creature is on the screen to be moved.
    fn sleep_until(&mut self, at: f32, seconds: f32, cx: &mut Context<ChatView>) {
        // A run that steps motion by hand draws a frame at each step, and a timer of the wall clock would be nobody's time there.
        if widgets::step_mode() {
            return;
        }
        let wait = Duration::from_secs_f32((at - seconds).max(0.0));
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| this.mascot.woke(cx));
        });
        self.asleep = Some((at, task));
    }

    /// The task's time has come. It is spent, and the frame it asks for sets the next one; a creature that was not drawn (the room's content is
    /// in its way, or the pane is too small) asks for nothing, and the first frame of the window after that sets the task again.
    fn woke(&mut self, cx: &mut Context<ChatView>) {
        self.asleep = None;
        if self.heard.drawn.get() {
            cx.notify();
        }
    }

    /// Whether a task is asleep: the proof that a creature that must not move has made no timer.
    #[cfg(test)]
    pub(in crate::chat_ui) fn is_asleep(&self) -> bool {
        self.asleep.is_some()
    }

    /// How many inputs the pane has told it of.
    #[cfg(test)]
    pub(in crate::chat_ui) fn inputs(&self) -> u32 {
        self.heard.count.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::mascot::engine::{next_change, state_at};

    #[test]
    fn a_creature_that_may_not_move_rests_and_asks_for_nothing() {
        for seconds in [0.0, 3.0, 19.0, 21.0, 500.0] {
            assert_eq!(beat(false, seconds, 0.0, 7), Beat { state: REST_CORNER, next: Next::Nothing }, "at {seconds} s");
        }
    }

    #[test]
    fn a_creature_that_has_been_awake_lives_the_engines_schedule_and_asks_at_its_next_change() {
        for seed in [1_u64, 3, 41, 9_000] {
            let mut seconds = 0.0_f32;
            let mut frames = 0;
            loop {
                let now = beat(true, seconds, 0.0, seed);
                let Next::At(at) = now.next else { break };
                assert_eq!(now.state, state_at(seconds, seed), "seed {seed} at {seconds} s: what is drawn is the engine's picture");
                assert!(at > seconds, "seed {seed}: the next frame is after this one ({at} after {seconds})");
                assert!(at <= REST_AFTER, "seed {seed}: no frame is asked for past the rest at {REST_AFTER} s ({at})");
                match next_change(seconds, seed) {
                    Some(change) if change < REST_AFTER => assert_eq!(at, change, "seed {seed}: the frame is at the engine's next change"),
                    _ => assert_eq!(at, REST_AFTER, "seed {seed}: and the rest is the frame when no change comes first"),
                }
                seconds = at;
                frames += 1;
                assert!(frames < 400, "seed {seed}: a creature that never rests");
            }
            assert_eq!(seconds, REST_AFTER, "seed {seed}: it came to its rest at the time of the rest");
            assert!(frames < 80, "seed {seed}: {frames} frames in 20 s is more than the study's 87 a minute allows");
        }
    }

    #[test]
    fn after_the_quiet_it_is_the_rest_frame_and_then_it_waits_for_an_input_and_never_for_a_clock() {
        for seconds in [20.0_f32, 20.01, 33.0, 4_000.0] {
            assert_eq!(beat(true, seconds, 0.0, 5), Beat { state: REST_CORNER, next: Next::OnInput }, "at {seconds} s of silence");
        }
        // The frame that draws the rest is the last one that is asked for, whatever the engine had in store after it.
        assert_eq!(beat(true, 19.999, 0.0, 5).next, Next::At(20.0));
    }

    #[test]
    fn an_input_gives_it_another_twenty_seconds_from_that_input() {
        // At rest at 30 s; an input at 31 s: the beat at 31 moves again and its rest is at 51.
        let moving = beat(true, 31.0, 31.0, 5);
        assert_eq!(moving.state, state_at(31.0, 5));
        match moving.next {
            Next::At(at) => assert!(at > 31.0 && at <= 51.0, "{at}"),
            other => panic!("it should be moving: {other:?}"),
        }
        assert_eq!(beat(true, 51.0, 31.0, 5).next, Next::OnInput, "and it rests at 51");
        // An input a moment before the rest moves the rest back.
        match beat(true, 19.9, 19.9, 5).next {
            Next::At(at) => assert!(at > 19.9 && at <= 39.9, "{at}"),
            other => panic!("an input at 19.9 keeps it moving: {other:?}"),
        }
    }

    #[test]
    fn a_moment_is_the_tick_that_it_falls_in_and_a_hair_before_a_tick_is_that_tick() {
        let tick = 1.0 / engine::TICKS_A_SECOND as f32;
        assert_eq!(tick_of(0.0), 0.0);
        assert_eq!(tick_of(0.0999), tick_of(0.0667), "inside the second tick");
        assert!((tick_of(0.0999) - 0.0667).abs() < 1e-4);
        // Ticks as the engine names them (`k / 15` as an f32, which is sometimes a hair under the real time) are their own ticks.
        for k in 0..2_000_u32 {
            let named = (f64::from(k) / f64::from(engine::TICKS_A_SECOND)) as f32;
            assert_eq!(tick_of(named), named, "the tick {k} at {named} s is itself");
            assert_eq!(tick_of(named + tick * 0.5), named, "and half a tick after it is still it");
            assert_eq!(tick_of(named + tick * 0.98 - 0.001), named, "and so is the end of it");
        }
    }

    #[test]
    fn the_beat_is_one_for_all_of_a_tick_so_that_a_frame_between_two_wakes_never_sets_the_task_again() {
        for seed in [1_u64, 3, 41, 9_000] {
            for k in 0..(20 * engine::TICKS_A_SECOND) {
                let tick = k as f32 / engine::TICKS_A_SECOND as f32;
                let first = beat(true, tick, 0.0, seed);
                for part in [0.1_f32, 0.3, 0.5, 0.7, 0.9] {
                    let later = tick + part / engine::TICKS_A_SECOND as f32;
                    if later >= REST_AFTER {
                        continue;
                    }
                    assert_eq!(beat(true, later, 0.0, seed), first, "seed {seed}: {part} of the way through tick {k} is the same beat");
                }
            }
        }
    }

    #[test]
    fn the_rest_frame_is_the_corners_own_look_up_and_to_the_left() {
        let rest = beat(true, 25.0, 0.0, 9).state;
        assert_eq!(rest, REST_CORNER);
        assert!(rest.gaze.0 < 0.0 && rest.gaze.1 < 0.0, "the eyes look up and to the left, at the field: {:?}", rest.gaze);
        assert_eq!(rest.open, 1.0);
    }
}
