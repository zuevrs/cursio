//! The parts of a tab's row glide when the row changes its form (Rex Beta's tab morph).
//!
//! A row of the vertical list has three forms: its name alone on one line; its name over one quiet line (how the agent stands, for the eye's list, or the facts a person asked for, or
//! the model); and its name with the lines of its busy panes under it. A row changes form when facts arrive, when a second pane begins to work, when all but one
//! of its panes stop. It used to take the new form in the frame that found it: the row was taller at once and every row under it jumped. (The press of the funnel turns the whole list to
//! the other view, and that is the fade of `list_motion::SWAP`, which moves no row: the rows take the forms of the other view at once, `MorphMemory::view_turned`.) Rex Beta carries each part of a tab from where it was to where it is on one
//! critically damped spring and fades what comes or goes; this does the same, and keeps the arithmetic apart from the window, so that every case is a test (`morph_tests.rs`).
//!
//! A row's form is a `Shape`: how tall its box is, what stands under its name, and how tall the lines of its busy panes are, as the model counts them and never as a frame drew them.
//! `Morph::follow` says what a frame does about a shape:
//!
//! - A shape that differs from the last one glides the three heights from where they are to the new ones on one spring (`SPRING`), together. The box of the second line opens as the row does,
//!   so the name keeps its place in the middle of a row that grows, and the rows under it slide by the same distance at every moment. A shape that changes before the glide has ended turns
//!   it where it is and at the speed it has (`Glide::retarget`).
//! - What comes into the shape fades in and what leaves it fades out (`Fade`), each part on its own wait and time: the second line waits a little, so that the row has begun to open under
//!   it, and the lines of the busy panes wait longer, until the name's row has settled; both leave faster than they come. A fade that is turned half way goes on from how clear the part is.
//! - The same shape changes nothing. A row that was not in the list a frame ago has no memory and is at rest in its form: nothing glides when a tab is opened or the list comes back.
//!
//! Where motion is not wanted (`widgets::moves`: a scripted run, Reduce motion) `Morph::drawn` is the new form at once, as every move of the window is, and at rest it asks for no frame.

use crate::design::motion::Curve;
use crate::design::springs::{Glide, Spring};
use crate::widgets;
use std::time::{Duration, Instant};

/// The way the parts of a row go from one form to the next. Mass 1, stiffness 520 and damping 46 at the window's speed (`springs::SPEED`): a damping ratio of 1.009, so it never
/// steps past its end, and it is within two in a hundred of it after a quarter of a second.
pub const SPRING: Spring = Spring::new(130.0, 23.0);

/// How tall the line of how an agent stands, or of its model, is under a name: what the row gives its text.
pub const LINE: f32 = 15.0;

/// How tall a line of facts is: the facts of a row are 11 points, and `tab_facts::facts_line` gives such a line 3.5 more.
pub const FACTS_LINE: f32 = 14.5;

/// A time that something waits, then takes, on a curve: how a part comes clear or goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    pub delay: Duration,
    pub time: Duration,
    pub curve: Curve,
}

impl Fade {
    const fn new(delay_ms: u64, time_ms: u64, curve: Curve) -> Fade {
        Fade { delay: Duration::from_millis(delay_ms), time: Duration::from_millis(time_ms), curve }
    }

    /// How far along it is `elapsed` after it was set: 0 until its wait is over, exactly 1 at its end.
    pub fn at(self, elapsed: Duration) -> f32 {
        if self.time.is_zero() {
            return 1.0;
        }
        self.curve.at(elapsed.saturating_sub(self.delay).as_secs_f32() / self.time.as_secs_f32())
    }

    /// How long after it was set it is over.
    pub fn end(self) -> Duration {
        self.delay + self.time
    }
}

/// The line under a name comes in 80 ms after the row has begun to open, over 200 ms.
pub const DETAIL_IN: Fade = Fade::new(80, 200, Curve::EASE_OUT);
/// It goes in 120 ms, before the row has closed over it.
pub const DETAIL_OUT: Fade = Fade::new(0, 120, Curve::EASE_OUT);
/// The lines of the busy panes come in 120 ms after the name's row has begun to shrink back, over 300 ms.
pub const EACH_IN: Fade = Fade::new(120, 300, Curve::EASE_OUT);
/// They go in 180 ms.
pub const EACH_OUT: Fade = Fade::new(0, 180, Curve::EASE_OUT);

/// What stands under the name of a row in one form. A row has at most one of these, and none while the lines of its busy panes are under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    None,
    /// How the agent stands, and for how long: the eye's second line.
    State,
    /// What the tab knows of itself, for a person who asked the list for it.
    Facts,
    /// The agent's word and its model, for the list that says them.
    Model,
}

impl Detail {
    /// How tall its line is.
    pub fn height(self) -> f32 {
        match self {
            Detail::None => 0.0,
            Detail::Facts => FACTS_LINE,
            Detail::State | Detail::Model => LINE,
        }
    }

    fn clear(self) -> f32 {
        if self == Detail::None { 0.0 } else { 1.0 }
    }
}

/// A row's form, as the model counts it: the height of its box, what stands under its name, and the height of the lines of its busy panes (none for 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub row: f32,
    pub detail: Detail,
    pub each: f32,
}

impl Shape {
    fn sizes(self) -> [f32; 3] {
        [self.row, self.detail.height(), self.each]
    }

    fn each_clear(self) -> f32 {
        if self.each > 0.0 { 1.0 } else { 0.0 }
    }
}

/// How clear one part is: where it stood, where it goes, and when it set out.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Clearness {
    from: f32,
    to: f32,
    since: Instant,
    fade: Fade,
}

impl Clearness {
    fn resting(at: f32, now: Instant) -> Clearness {
        Clearness { from: at, to: at, since: now, fade: DETAIL_IN }
    }

    fn at(&self, now: Instant) -> f32 {
        let way = self.fade.at(now.saturating_duration_since(self.since));
        if way >= 1.0 { self.to } else { self.from + (self.to - self.from) * way }
    }

    /// It goes toward `to` from how clear it is at `now`, on `coming` if that is clearer and on `going` if it is less.
    fn turn(&mut self, to: f32, coming: Fade, going: Fade, now: Instant) {
        if to == self.to {
            return;
        }
        let here = self.at(now);
        self.fade = if to > here { coming } else { going };
        self.from = here;
        self.to = to;
        self.since = now;
    }

    /// Whether it has nowhere to go or has got there.
    fn settled(&self, now: Instant) -> bool {
        self.from == self.to || now.saturating_duration_since(self.since) >= self.fade.end()
    }
}

/// What a frame draws of one row: its height, and the two parts that come and go with how tall and how clear they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    /// How tall the box of the row is.
    pub row: f32,
    /// The line under the name that is drawn, or none. A line that is going is drawn as it was, for as long as it has any clearness.
    pub detail: Detail,
    /// How tall the box of that line is, and how clear it is.
    pub detail_height: f32,
    pub detail_clear: f32,
    /// How tall the group of the lines of the busy panes is, and how clear it is. A group that is going keeps its room for as long as it has any height, and its lines
    /// are drawn as they were while they have any clearness.
    pub each_height: f32,
    pub each_clear: f32,
    /// Whether anything of the row is still on its way. Only then does the row give its parts boxes of their own: at rest it is drawn as it always was.
    pub moving: bool,
}

impl Parts {
    /// A row at rest in `shape`.
    pub fn resting(shape: Shape) -> Parts {
        Parts {
            row: shape.row,
            detail: shape.detail,
            detail_height: shape.detail.height(),
            detail_clear: shape.detail.clear(),
            each_height: shape.each,
            each_clear: shape.each_clear(),
            moving: false,
        }
    }
}

/// The glide of one row between its forms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Morph {
    /// The form it is in, or going to.
    shape: Shape,
    /// The row's height, the line under the name and the group of lines, on one spring.
    sizes: Glide<3>,
    detail: Clearness,
    each: Clearness,
    /// The line that last stood under the name, so that one that is going is drawn as it was.
    shown: Detail,
}

impl Morph {
    /// A row at rest in `shape`.
    pub fn resting(shape: Shape, now: Instant) -> Morph {
        Morph {
            shape,
            sizes: Glide::resting(SPRING, shape.sizes(), now),
            detail: Clearness::resting(shape.detail.clear(), now),
            each: Clearness::resting(shape.each_clear(), now),
            shown: shape.detail,
        }
    }

    /// What a frame does about `shape`: `before` is what the frame before left, none for a row that was not in the list then.
    pub fn follow(before: Option<Morph>, shape: Shape, now: Instant) -> Morph {
        let Some(mut morph) = before else {
            return Morph::resting(shape, now);
        };
        if morph.shape == shape {
            return morph;
        }
        morph.sizes.retarget(shape.sizes(), now);
        morph.detail.turn(shape.detail.clear(), DETAIL_IN, DETAIL_OUT, now);
        morph.each.turn(shape.each_clear(), EACH_IN, EACH_OUT, now);
        if shape.detail != Detail::None {
            morph.shown = shape.detail;
        }
        morph.shape = shape;
        morph
    }

    /// What a frame at `now` draws: the new form at once where motion is not wanted (`widgets::moves`).
    pub fn drawn(&self, now: Instant) -> Parts {
        self.parts_at(now, widgets::moves())
    }

    /// What a frame at `now` draws when motion is wanted, or is not: the arithmetic of `drawn`, which asks the window, so that a test can say.
    pub fn parts_at(&self, now: Instant, moves: bool) -> Parts {
        let [row, detail_height, each_height] = if moves && !self.sizes.settled(now) { self.sizes.at(now) } else { self.sizes.target() };
        let clear = |track: &Clearness| if moves { track.at(now) } else { track.to };
        let (detail_clear, each_clear) = (clear(&self.detail), clear(&self.each));
        let detail = match self.shape.detail {
            Detail::None if detail_clear > 0.0 => self.shown,
            shape => shape,
        };
        Parts {
            row,
            detail,
            detail_height,
            detail_clear,
            each_height,
            each_clear,
            moving: moves && !(self.sizes.settled(now) && self.detail.settled(now) && self.each.settled(now)),
        }
    }

    /// The form it is in, or going to.
    #[cfg(test)]
    pub fn shape(&self) -> Shape {
        self.shape
    }
}
