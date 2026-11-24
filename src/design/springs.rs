//! The springs of the window: the few ways a thing here may MOVE, as one table, and the one knob that makes all of them quicker or
//! slower together.
//!
//! A spring is a stiffness and a damping on a unit mass. Of those two numbers come how a thing runs (quick at first, then settling,
//! and for some a small step past the end and back), and what a curve cannot say: what it does when it is TURNED half way. It goes
//! on from where it is at the speed it has, toward the new end, so a zoom that is put back while it grows, or a line that is sent on
//! to a third pane, does not jump to where the last move was meant to end and does not stop dead either.
//!
//! A move is a pure function of time: GPUI's exact step of the oscillator, from where the move began, the state it began in and its
//! target. Nothing is added up from frame to frame, so a slow frame or a fast one cannot change where a thing is, and a test says
//! where it is at any millisecond. Where motion is not wanted (`widgets::moves`: a scripted run, Reduce motion) `Glide::drawn` is
//! the end at once, as every other move of the window is.
//!
//! Speed: a spring made `s` times quicker has `s` squared times the stiffness and `s` times the damping. It keeps its damping ratio,
//! so its overshoot, and every time of it is divided by `s` (`Spring::quicker`). `SPEED` is the one knob of the table.

use std::time::{Duration, Instant};

use gpui_kit::{SpringConfig, SpringState, sampled_easing};

use crate::config::AnimationStyle;
use crate::widgets;

/// How quick the whole table runs. The presets below are numbers measured on the web, for a page where a card takes about half a second
/// to settle; a window's chrome moves a few dozen points and is waited for, so it is twice as quick: a lit square that Settle brings in
/// reaches the peak of its small overshoot in 135 ms, and Soft is over in about a quarter of a second. One knob and not one for each
/// preset, so that a person who finds the window too quick or too slow has one number to say.
pub const SPEED: f32 = 2.0;

/// How near its end a move must be to be over, in the unit that it moves in: a tenth of a point, which no screen shows. A move is also
/// over only when it has slowed to what that distance allows (`SpringConfig::is_settled`), so a thing that is only passing its end is not.
pub const WITHIN: f32 = 0.1;

/// The same for a move from 0 to 1 that is read through `Spring::ease` (an opacity, the mix of two colours): three in a thousand of the
/// way, under what an eight-bit channel can show.
pub const UNIT_WITHIN: f32 = 0.003;

/// One way to move: a stiffness and a damping on a unit mass, as the table has them before the knob (`SPEED`) is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub stiffness: f32,
    pub damping: f32,
}

/// A thing that keeps up with a hand: a slider's thumb, anything that is told where to be on every frame. Stiff, and a little under critical
/// damping, so it follows closely and never swings. No window has one yet, so only the tests of the table read it.
#[cfg(test)]
pub const FOLLOW: Spring = Spring::new(900.0, 54.0);
/// A thing that arrives and settles: the lit square of the rail. It runs a little past the end (about 4 per cent of the move) and comes
/// back, which is what makes an arrival read as a thing with weight and not as a slide.
pub const SETTLE: Spring = Spring::new(280.0, 24.0);
/// A thing that goes from one place to another and must not swing: a pane that grows to the size of the tab, the line that goes from a
/// pane to the next, a label that travels along a bar. Damped to the edge of critical, so it has no overshoot at all and is the quiet one.
pub const SOFT: Spring = Spring::new(260.0, 32.0);
/// The other way the panes, the line round the pane in front and the list of tabs may move (`animation_style`: Natural): a little slower than Soft and with a slight swing, about 1 per cent
/// of the move past its end. In the table's numbers, before the knob: at `SPEED` it is a stiffness of 340 and a damping of 31.
pub const NATURAL: Spring = Spring::new(85.0, 15.5);
/// A thing that comes into being and should be noticed: a chip that has just been added. Quick, and about 11 per cent past the end.
pub const POP: Spring = Spring::new(520.0, 26.0);
/// A thing that only changes its strength: an opacity, a wash. Quick and calm, under one per cent past the end.
pub const FADE: Spring = Spring::new(420.0, 36.0);
/// A pane that comes in, and the panes that give way to it or take the room of one that went (`workspace::split_motion`): the spring of Rex Beta's
/// panes, a stiffness of 340 and a damping of 28.95 at the table's speed. It runs about 2 per cent past its end and comes back, and is over in about
/// half a second.
pub const PANE: Spring = Spring::new(85.0, 14.475);

impl Spring {
    pub const fn new(stiffness: f32, damping: f32) -> Spring {
        Spring { stiffness, damping }
    }

    /// The same spring made `by` times quicker (or slower, under 1): the stiffness by `by` squared, the damping by `by`. Its damping ratio and
    /// its overshoot are what they were; every time it takes is divided by `by`.
    pub fn quicker(self, by: f32) -> Spring {
        Spring { stiffness: self.stiffness * by * by, damping: self.damping * by }
    }

    /// What GPUI steps: the spring at the table's speed (`SPEED`), on a unit mass.
    pub fn config(self) -> SpringConfig {
        let at_speed = self.quicker(SPEED);
        SpringConfig::new(at_speed.stiffness, at_speed.damping, 1.0)
    }

    /// How long a move from 0 to 1 takes to be over (`UNIT_WITHIN`): the time to give an animation that reads its way through `ease`.
    pub fn ease_run(self) -> Duration {
        sampled_easing(self.config(), UNIT_WITHIN).0
    }

    /// How far a move from 0 to 1 has gone when `done` (0 to 1) of `ease_run` has passed: 0 at the beginning, exactly 1 at the end, and a
    /// hair past 1 on the way for a spring that has an overshoot. For a thing that is not moved in points but is mixed (an opacity).
    pub fn ease(self, done: f32) -> f32 {
        sampled_easing(self.config(), UNIT_WITHIN).1(done)
    }
}

/// A move of `N` numbers at once (a point is 2, a box is 4) that share one spring and one clock. It is where the numbers are `at` a time, from
/// where the move began and the state it began in; `retarget` turns it at a time and goes on from there with the speed it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide<const N: usize> {
    spring: Spring,
    from: [SpringState; N],
    to: [f32; N],
    began: Instant,
}

impl<const N: usize> Glide<N> {
    /// A move that is at rest at `at` and has nowhere to go.
    pub fn resting(spring: Spring, at: [f32; N], now: Instant) -> Glide<N> {
        Glide::between(spring, at, at, now)
    }

    /// A move from `from`, standing still, to `to`, begun at `now`.
    pub fn between(spring: Spring, from: [f32; N], to: [f32; N], now: Instant) -> Glide<N> {
        Glide { spring, from: from.map(|position| SpringState { position, velocity: 0.0 }), to, began: now }
    }

    /// Where each number is and how fast it goes (its unit per second), `elapsed` after the beginning.
    fn state_after(&self, elapsed: Duration) -> [SpringState; N] {
        let seconds = elapsed.as_secs_f32();
        let config = self.spring.config();
        std::array::from_fn(|ix| config.step(self.from[ix], self.to[ix], seconds))
    }

    /// Where each number is and how fast it goes at `now` (a time before the beginning is the beginning).
    pub fn state(&self, now: Instant) -> [SpringState; N] {
        self.state_after(now.saturating_duration_since(self.began))
    }

    /// Where each number is at `now`.
    pub fn at(&self, now: Instant) -> [f32; N] {
        self.state(now).map(|state| state.position)
    }

    /// Where each number is `elapsed` after the beginning: for an animation that is told how far through its time it is (`done` of `run`).
    pub fn after(&self, elapsed: Duration) -> [f32; N] {
        self.state_after(elapsed).map(|state| state.position)
    }

    /// Where each number is at `now`, or its end where motion is not wanted and once the move is over (its own measure of over, `WITHIN`, is a tenth of a unit, which
    /// the window must not show as a place a tenth short): what a window draws.
    pub fn drawn(&self, now: Instant) -> [f32; N] {
        if widgets::moves() && !self.settled(now) { self.at(now) } else { self.to }
    }

    /// Where the move is going.
    pub fn target(&self) -> [f32; N] {
        self.to
    }

    /// The end of the move is `to` from `now` on. The numbers stay where they are and keep their speed; a target that is the same changes nothing.
    pub fn retarget(&mut self, to: [f32; N], now: Instant) {
        if to == self.to {
            return;
        }
        self.from = self.state(now);
        self.to = to;
        self.began = now;
    }

    /// Whether every number is at its end and has stopped, at `now`.
    pub fn settled(&self, now: Instant) -> bool {
        let config = self.spring.config();
        let state = self.state(now);
        (0..N).all(|ix| config.is_settled(state[ix], self.to[ix], WITHIN))
    }

    /// How long from its beginning the move takes to be over: the longest of its numbers. A thing that is told to animate for this long
    /// (`widgets::eased`, `with_animation`) is on the end when the animation is.
    pub fn run(&self) -> Duration {
        let config = self.spring.config();
        (0..N).map(|ix| config.settle_time(self.from[ix], self.to[ix], WITHIN)).max().unwrap_or(Duration::ZERO)
    }

    /// Whether a window must ask for another frame: motion is wanted, no script holds the clock, and the move is not over.
    pub fn wants_frame(&self, now: Instant) -> bool {
        widgets::moves() && !widgets::step_mode() && !self.settled(now)
    }
}

std::thread_local! {
    /// How the panes, the line round the pane in front and the list of tabs move in the window that is being drawn (`animation_style`). A window is one thread, and so is a test, so it
    /// is the thread's: what one window says is not what another is drawn with.
    static STYLE: std::cell::Cell<AnimationStyle> = const { std::cell::Cell::new(AnimationStyle::Snappy) };
}

/// Takes the style that the file says (the window does it at the top of every frame, so a change of the file is in the next frame).
pub fn set_style(style: AnimationStyle) {
    STYLE.with(|cell| cell.set(style));
}

/// The style the window is drawn with.
pub fn style() -> AnimationStyle {
    STYLE.with(std::cell::Cell::get)
}

/// The spring of a move of the panes or of the line round the pane in front: Soft, or Natural's.
pub fn pane() -> Spring {
    if style() == AnimationStyle::Natural { NATURAL } else { SOFT }
}

/// How far into its way a move of the panes or of the list of tabs is, from how far into its time (0 to 1): the curve that `snappy` gives for it, which is how it always was, or the way of
/// Natural's spring over the same time (it is a hair past 1 on the way, and exactly 1 at the end).
pub fn way(done: f32, snappy: impl Fn(f32) -> f32) -> f32 {
    if style() == AnimationStyle::Natural { NATURAL.ease(done) } else { snappy(done) }
}

/// Whether the panes, the line round the pane in front and the list of tabs move: motion is wanted (`widgets::moves`) and the style is not Off.
pub fn chrome_moves() -> bool {
    widgets::moves() && style() != AnimationStyle::Off
}
