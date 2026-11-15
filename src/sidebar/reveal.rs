//! The window's top buttons that show only under the pointer while the tab list is away (`chrome_when_list_away = "hover"`, design40, the owner's A759: Rex draws
//! its chrome only while the pointer is over it): the one rule that says whether the pill is on show now, the glide that it comes and goes on, and where its
//! capsules stand.
//!
//! The pill is what the first head wore in one row (`workspace/one_row.rs`): the window's own buttons, the way back for the list and Sessions. At rest none of it is
//! drawn and none of it takes a press: the place is a plain pane. It comes when the pointer is in the top strip at the left of the window (`Zone`), stays while the
//! pointer is in that strip or something that belongs to it is open, and goes `WAIT` after the pointer has left it. Like the drawer's rule (`hide.rs`) it needs a pointer, a clock
//! and what the window knows of the moment (`Moment`), and nothing else, so every case of it is a test without a window (`reveal_tests.rs`).
//!
//! What Rex does is only known from stills (the pill, and no motion in any of them), so the three numbers are the ones to try: 150 ms in, 300 ms out and 1.2 s of waiting,
//! each a name of the design's table (`design::motion`), and the strip is the row of the window's buttons, as far right as the pill goes and 160 points at least, which the pill never
//! leaves.

use crate::design::motion::{self, Curve, Move};
use std::time::{Duration, Instant};

/// How the pill comes: 150 ms (`motion::NORMAL`, the time a tray arrives in), quick at first and settling for the rest of it.
pub const COME: Move = Move { time: motion::NORMAL, curve: Curve::OUT_QUINT };

/// How the pill goes: 300 ms (`motion::SLOWER`), longer than it took to come, so that what leaves is still readable while the pointer is on its way back.
pub const GO: Move = Move { time: motion::SLOWER, curve: Curve::EASE_OUT };

/// How long the pill waits after the pointer has left the strip before it goes: 1.2 s (`motion::HOLD`). Long enough that a hand that slips off the strip on its way to a
/// button does not lose it, and that a person who looks away and back finds it still there.
pub const WAIT: Duration = motion::HOLD;

// How far down the strip goes is the row the window's buttons and the heads stand in: the bar's own height (`workspace::bar_row`, 44 points in the comfortable look and 38 in the
// compact one), or the foot of the capsules where they stand lower than that (40 points in the compact look). The window says it (`Zone::of`).

/// How far to the right the strip goes at least, in design points: the pill is 150 wide at the usual scale, and the strip is never narrower than the pill and a margin of
/// `ZONE_MARGIN` (a window drawn at a smaller scale has a wider pill in design points).
pub const ZONE_WIDTH: f32 = 160.0;

/// What the strip keeps beyond the right edge of the pill, in design points.
pub const ZONE_MARGIN: f32 = 12.0;

/// The narrowest window that hides its buttons, in design points (`workspace::chrome_pill`): a narrower one keeps them drawn, as it keeps its list away only under 480.
pub const NARROW: f32 = 700.0;

/// How far the first capsule stands from the window's edge, in REAL points (the window's own buttons are the system's: they are not scaled and neither is where they stand).
pub const EDGE: f32 = 10.0;

/// The room between the capsule's edge and the window's own buttons at each end of it, in real points: the first button's left edge stands `PAD` inside the capsule's left edge
/// (the window puts it at `EDGE + PAD`) and the last button's right edge `PAD` inside its right edge, so that the three are centred in their capsule along it.
pub const PAD: f32 = 8.0;

/// How big the system draws the window's own three buttons, in real points (`macos::lights_size` asks the window): one button is `diameter` across and the left edge of each is
/// `pitch` from the left edge of the one before it. It is what the capsule behind them is made for, so that it fits whatever the system draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightsSize {
    pub diameter: f32,
    pub pitch: f32,
}

impl LightsSize {
    /// 12 across on a pitch of 20: the numbers the code took for the system's before it asked. They stand where there is no window to ask (the offscreen app, a window of another
    /// system) and for the window's first placing, which is made before the window exists.
    pub const USUAL: LightsSize = LightsSize { diameter: 12.0, pitch: 20.0 };

    /// How wide the capsule behind the three buttons is, in real points: the buttons themselves (two pitches and a diameter) and `PAD` at each end.
    pub fn capsule(self) -> f32 {
        2.0 * self.pitch + self.diameter + 2.0 * PAD
    }
}

/// How tall a capsule is, in design points: a button of the bar (`design::rhythm::CONTROL`, 28) and `INSIDE` of room above and below it. It is the height of every plate
/// (`design::rhythm::PLATE`).
pub const CAPSULE: f32 = crate::design::rhythm::PLATE;

/// The room round the buttons inside their capsule, and between two of them, in design points.
pub const INSIDE: f32 = crate::design::rhythm::PLATE_ROOM;

/// The space between two capsules, in design points.
pub const BETWEEN: f32 = 6.0;

/// The strip that brings the pill, in design points from the window's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub width: f32,
    pub height: f32,
}

impl Zone {
    /// The strip for a pill whose right edge is `right` design points from the window's edge, in a row `row` high.
    pub fn of(right: f32, row: f32) -> Zone {
        Zone { width: ZONE_WIDTH.max(right + ZONE_MARGIN), height: row.max(1.0) }
    }

    /// Whether a pointer at `at` is in the strip.
    pub fn holds(self, at: Option<(f32, f32)>) -> bool {
        at.is_some_and(|(x, y)| (0.0..self.width).contains(&x) && (0.0..self.height).contains(&y))
    }
}

/// What the window knows when it asks. All of it is read now and none of it is kept here.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// The strip that brings the pill and holds it.
    pub zone: Zone,
    /// The strip is the app's to take: the window is in front, nothing is being carried over it, and what is under the pointer is no program that asked for the mouse.
    pub free: bool,
    /// A button is down: a text being selected, a divider, the window itself being dragged. Nothing is brought by a pointer that drags.
    pub pressed: bool,
    /// Something that belongs to the pill is open: a menu that hangs from the corner. It stays while the menu does, and goes `WAIT` after it is shut.
    pub held: bool,
    /// Something covers the window (the palette, the overview, a sheet): the pill neither comes nor stays.
    pub covered: bool,
}

/// What the rule keeps between two questions: whether the pill is up, since when the pointer has been away, and where it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pill {
    up: bool,
    /// Since when the pointer has been away from a pill that is up; none while it is in the strip and while something holds it.
    off_since: Option<Instant>,
    /// Where the pointer is in the window, in design points; none outside it.
    at: Option<(f32, f32)>,
}

impl Pill {
    /// Whether the pill is up as of the last answer.
    pub fn is_up(&self) -> bool {
        self.up
    }

    /// Where the pointer was last put (what a test reads of what `forget` keeps).
    #[cfg(test)]
    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.at
    }

    /// The pointer is at `at`, or has left the window (`None`). This only notes it: `settle` is what answers.
    pub fn point(&mut self, at: Option<(f32, f32)>) {
        // A pointer with no place (not a number) is nowhere.
        self.at = at.filter(|(x, y)| x.is_finite() && y.is_finite());
    }

    /// THE rule: whether the pill is up now. It is asked after every pointer move, at every frame and when the timer of the wait ends, and moves the pill up or down itself.
    pub fn settle(&mut self, moment: &Moment, now: Instant) -> bool {
        if moment.covered {
            self.forget();
            return false;
        }
        let in_zone = moment.zone.holds(self.at);
        if !self.up {
            if in_zone && moment.free && !moment.pressed {
                self.up = true;
                self.off_since = None;
            }
        } else if in_zone || moment.held {
            self.off_since = None;
        } else {
            let since = *self.off_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= WAIT {
                self.up = false;
                self.off_since = None;
            }
        }
        self.up
    }

    /// A button went down where the pointer is: a press anywhere but in the strip puts the pill away without waiting, unless something of the pill's is open (a menu to be
    /// dismissed is not the pane's press). A press in the strip stays: it is on a button, or on the head under the pill's gap, and the pill is what the pointer is over.
    pub fn press(&mut self, moment: &Moment) {
        if self.up && !moment.held && !moment.zone.holds(self.at) {
            self.up = false;
            self.off_since = None;
        }
    }

    /// The pill is put away at once and none waits to come back: the window stopped hiding its buttons, or something covers it. Where the pointer is stays known.
    pub fn forget(&mut self) {
        self.up = false;
        self.off_since = None;
    }

    /// How long until the pill would go if nothing changed: what the timer is set to. None when no clock is running (it is not up, the pointer is in the strip, or
    /// something holds it).
    pub fn leaves_in(&self, now: Instant) -> Option<Duration> {
        let since = self.off_since?;
        Some(WAIT.saturating_sub(now.saturating_duration_since(since)))
    }
}

/// How the pill last came or went: where it was then (0 is away, 1 is all in), where it goes, and when it began. The time and the curve are those of its direction (`COME`, `GO`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    from: f32,
    to: f32,
    since: Instant,
}

impl Glide {
    pub fn new(from: f32, to: f32, since: Instant) -> Glide {
        Glide { from, to, since }
    }

    /// The move that this glide is: the way in, or the way out.
    pub fn tempo(self) -> Move {
        if self.to >= self.from { COME } else { GO }
    }

    /// How far in the pill is at `now`.
    pub fn at(self, now: Instant) -> f32 {
        let tempo = self.tempo();
        let done = now.saturating_duration_since(self.since).as_secs_f32() / tempo.time.as_secs_f32();
        // At rest it is where it goes to the last bit: a sum of two floats is not always the one it was made of.
        if done >= 1.0 { self.to } else { self.from + (self.to - self.from) * tempo.curve.at(done.max(0.0)) }
    }

    /// Whether its time is over.
    pub fn over(self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= self.tempo().time
    }
}

/// Where the capsules stand, in design points from the window's top left corner, for the buttons the corner has: the window's own buttons in the first capsule (where the
/// system has them), the way back for the list and Sessions in the second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The capsule of the window's own buttons: where it begins and how wide it is; none where there are none (a window that is not a Mac's).
    pub lights: Option<(f32, f32)>,
    /// The capsule of the buttons of the corner, the same; none where there is no button.
    pub buttons: Option<(f32, f32)>,
    /// Where the last capsule ends.
    pub right: f32,
}

/// The shape for `buttons` buttons of the corner, at the interface scale `scale` (design points are real points over it), with a capsule for the window's own buttons where `lights`
/// gives its width in real points (`LightsSize::capsule`: the system's buttons are not scaled and neither is the room they need), none where it is `None`.
pub fn shape(scale: f32, buttons: usize, lights: Option<f32>) -> Shape {
    let scale = scale.max(0.5);
    let edge = EDGE / scale;
    let mut right = edge;
    let first = lights.map(|real| {
        let width = real / scale;
        right += width;
        (edge, width)
    });
    let second = (buttons > 0).then(|| {
        if first.is_some() {
            right += BETWEEN;
        }
        let left = right;
        let width = buttons as f32 * crate::design::rhythm::CONTROL + (buttons - 1) as f32 * INSIDE + 2.0 * INSIDE;
        right += width;
        (left, width)
    });
    Shape { lights: first, buttons: second, right }
}
