//! The window's top buttons that show only under the pointer while the tab list is away (`chrome_when_list_away = "hover"`, design40, the owner's A759: Rex draws
//! its chrome only while the pointer is over it): the one rule that says whether the pill is on show now, the glide that it comes and goes on, and where its
//! capsules stand.
//!
//! The pill is what the first head wore in one row (`workspace/one_row.rs`): the window's own buttons, the way back for the list and Sessions. At rest none of it is
//! drawn and none of it takes a press: the place is a plain pane. It comes the moment the pointer is in the band along the top of the window (`Zone`), stays while the pointer
//! is in that band or in the margin under it or something that belongs to it is open, and goes the moment none of that is so: nothing waits. Like the drawer's rule (`hide.rs`) it
//! needs a pointer and what the window knows of the moment (`Moment`), and nothing else, so every case of it is a test without a window (`reveal_tests.rs`). The one row that does wait
//! is the title row of the list (`Wait`, his A1234c): it is brought by the very top of the window alone, and a pointer that only passes there neither brings it nor drops it.
//!
//! The numbers are those of Rex's own top buttons, read from its code (his A1044a-b of 2026-11-21): they come in 120 ms and go in 120 ms, fading and sliding eight points (they stand
//! eight points nearer the window's top edge at rest and come down to their place as they fade in), on an ease-out going in and an ease-in coming out; the band that brings them
//! is as wide as the window, from its top edge down to the foot of the capsules; the twelve points under that band keep a pill that is up, so that a pointer that slips out of the
//! band for a moment does not lose it, and bring nothing; and there is no timer.

use crate::design::motion::{self, Move};
use std::time::{Duration, Instant};

/// How the pill comes: 120 ms, an ease-out (`motion::CHROME_IN`).
pub const COME: Move = motion::CHROME_IN;

/// How the pill goes: 120 ms, an ease-in (`motion::CHROME_OUT`).
pub const GO: Move = motion::CHROME_OUT;

/// How far toward the window's top edge the pill stands when it is away, in design points: it comes down this far as it fades in and goes up this far as it fades out. It is the number of the bar's own row
/// that hides with its strip (`design::STRIP_SLIDE`), named once: the pill and that row are ONE rule at the top of the window (his A1144d), and `reveal_tests.rs` pins that they share their numbers.
pub const SLIDE: f32 = crate::design::STRIP_SLIDE;

/// How far up from its place the pill stands when it is `reveal` of the way in (0 away, 1 all in), as a distance to add to its top: `SLIDE` points up at 0 and none at 1, on the same
/// curve as its fade, so that the two are one move.
pub fn lift(reveal: f32) -> f32 {
    -SLIDE * (1.0 - reveal.clamp(0.0, 1.0))
}

// How far down the band goes is the row the window's buttons and the heads stand in: the bar's own height (`workspace::bar_row`, 44 points in the comfortable look and 38 in the
// compact one), or the foot of the capsules where they stand lower than that (40 points in the compact look). The window says it (`Zone::across`).

/// How far to the right the band of a corner pill goes at least, in design points (a Windows window's pill: it has no band along the whole top): the pill is 150 wide at the usual scale, and
/// the band is never narrower than the pill and a margin of `ZONE_MARGIN` (a window drawn at a smaller scale has a wider pill in design points).
pub const ZONE_WIDTH: f32 = 160.0;

/// What the band keeps beyond the pill, in design points: below the band, where it keeps a pill that is up and brings none (a pointer that slips out of the band does not lose the pill), and
/// at the side of a corner pill's band. It is the margin of the strip and of the bar's row that hides with it (`design::STRIP_MARGIN`), named once.
pub const ZONE_MARGIN: f32 = crate::design::STRIP_MARGIN;

/// The narrowest window that hides its buttons, in design points (`workspace::chrome_pill`): a narrower one keeps them drawn, as it keeps its list away only under 480.
pub const NARROW: f32 = 700.0;

/// How far the first capsule stands from the window's edge, in REAL points (the window's own buttons are the system's: they are not scaled and neither is where they stand).
pub const EDGE: f32 = 10.0;

/// How big the system draws the window's own three buttons, in real points (`macos::lights_size` asks the window): one button's frame is `diameter` across and `height` high, and the left
/// edge of each is `pitch` from the left edge of the one before it. It is what the capsule behind them is made for, so that it fits whatever the system draws. The two sizes are not always
/// one: the classic buttons (the ones macOS 15 draws) have a frame 14 across and 16 high round a circle of 12, and the system puts a button's centre half its HEIGHT below the top it is told,
/// so the place down the capsule is made from `height` and the room along it from `diameter`. The capsule is Rex Beta's own rule for its row (0x1000f9568): the buttons' span and, at each end,
/// the room that makes the first and the last concentric with the end of the capsule, so it is as wide as two pitches and its own thickness, whatever the buttons are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightsSize {
    pub diameter: f32,
    pub height: f32,
    pub pitch: f32,
}

impl LightsSize {
    /// 12 across on a pitch of 20: the numbers the code took for the system's before it asked. They stand where there is no window to ask (the offscreen app, a window of another
    /// system) and for the window's first placing, which is made before the window exists.
    pub const USUAL: LightsSize = LightsSize::square(12.0, 20.0);

    /// A button whose frame is as high as it is wide.
    pub const fn square(diameter: f32, pitch: f32) -> LightsSize {
        LightsSize { diameter, height: diameter, pitch }
    }

    /// The room between the capsule's edge and the window's own buttons at each end of it, in real points: the first button's left edge stands this far inside the capsule's left edge (the
    /// window puts it at `EDGE` and this) and the last button's right edge as far inside its right edge, so that the three are centred in their capsule along it and the first is as far from
    /// the end as it is from the top: half of what the capsule has over a button's frame. This is the pill's capsule (the pill has none to draw since b4484; the tests keep its thickness as the one
    /// the lights' placement is read against); the bar's row asks `pad_in` for its own.
    #[cfg(test)]
    pub fn pad(self) -> f32 {
        self.pad_in(CAPSULE)
    }

    /// `pad` for a capsule that is `thick` across: the capsule of the bar's row along the top is the row's own, 34 or 32, thicker than the pill's (`thick` is taken for real points as `CAPSULE` is).
    pub fn pad_in(self, thick: f32) -> f32 {
        ((thick - self.diameter) / 2.0).max(0.0)
    }

    /// How wide the capsule behind the three buttons is, in real points: the buttons themselves (two pitches and a diameter) and `pad` at each end, which is two pitches and the capsule's own
    /// thickness.
    pub fn capsule(self) -> f32 {
        self.capsule_in(CAPSULE)
    }

    /// `capsule` for a capsule that is `thick` across: two pitches and `thick`, whatever the buttons' diameter is, as long as the capsule is the thicker of the two.
    pub fn capsule_in(self, thick: f32) -> f32 {
        2.0 * self.pitch + self.diameter + 2.0 * self.pad_in(thick)
    }
}

/// How thick a capsule is, in design points: a disc of a button of the pill and its hairline above and below it. It is the thickness of every plate that has no chips of its own
/// (`design::rhythm::PLATE`, 26: the capsule of Rex Beta's row of its sidebar layout, 0x1000c0740).
pub const CAPSULE: f32 = crate::design::rhythm::PLATE;

/// The band that brings the pill, in design points from the window's top left corner (from its top right one on Windows): `width` across and `height` down, and `margin` more below it that
/// keeps a pill that is up and brings none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub width: f32,
    pub height: f32,
    pub margin: f32,
    /// How far down the pointer brings a pill that is away: all of `height` unless the band says less (`with_strip`). A press is on the pill's own place all the way down `height`, whatever this is.
    pub bring: f32,
}

impl Zone {
    /// The band of a Mac's window: as wide as the window (`window` design points), `foot` high (the foot of the capsules, or the row's if that is lower), and the margin of
    /// `ZONE_MARGIN` under it.
    pub fn across(window: f32, foot: f32) -> Zone {
        let foot = foot.max(1.0);
        Zone { width: window.max(1.0), height: foot, margin: ZONE_MARGIN, bring: foot }
    }

    /// The band of a pill at a corner of a window of Windows, whose far edge is `right` design points from that corner, in a row `row` high: as far as the pill goes and `ZONE_MARGIN`
    /// (`ZONE_WIDTH` at least), with the same margin under it.
    pub fn of(right: f32, row: f32) -> Zone {
        let row = row.max(1.0);
        Zone { width: ZONE_WIDTH.max(right + ZONE_MARGIN), height: row, margin: ZONE_MARGIN, bring: row }
    }

    /// The same band that brings the pill only in its top `strip` points, and holds a pill that is up in all of `height` and the margin as before. It is the title row of the list: what stands under
    /// that row (the chip of the projects, the first rows of the tabs) is where the pointer goes for them, and the row that came for the pointer on its way took them from under it (his A1234c).
    pub fn with_strip(self, strip: f32) -> Zone {
        Zone { bring: strip.clamp(1.0, self.height), ..self }
    }

    /// Whether a pointer at `at` is in the band: a press there is on the pill's own place, and a pill that is up is kept by it.
    pub fn in_band(self, at: Option<(f32, f32)>) -> bool {
        self.holds(at, 0.0)
    }

    /// Whether a pointer at `at` is where it brings a pill that is away: the band, or the top of it that `with_strip` leaves.
    pub fn in_strip(self, at: Option<(f32, f32)>) -> bool {
        at.is_some_and(|(x, y)| (0.0..self.width).contains(&x) && (0.0..self.bring).contains(&y))
    }

    /// Whether a pointer at `at` is in the band or in the margin under it: it keeps a pill that is up.
    pub fn in_reach(self, at: Option<(f32, f32)>) -> bool {
        self.holds(at, self.margin)
    }

    fn holds(self, at: Option<(f32, f32)>, below: f32) -> bool {
        at.is_some_and(|(x, y)| (0.0..self.width).contains(&x) && (0.0..self.height + below).contains(&y))
    }
}

/// What the window knows when it asks. All of it is read now and none of it is kept here.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// The band that brings the pill and the margin that keeps it.
    pub zone: Zone,
    /// The band is the app's to take: the window is in front, nothing is being carried over it, and what is under the pointer is no program that asked for the mouse.
    pub free: bool,
    /// A button is down: a text being selected, a divider, the window itself being dragged. Nothing is brought by a pointer that drags.
    pub pressed: bool,
    /// Something that belongs to the pill is open: a menu that hangs from the corner. It stays while the menu does, and goes when the menu is shut, if the pointer is past the margin by then.
    pub held: bool,
    /// Something covers the window (the palette, the overview, a sheet): the pill neither comes nor stays.
    pub covered: bool,
}

/// What the rule keeps between two questions: whether the pill is up, and where the pointer is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pill {
    up: bool,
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

    /// THE rule: whether the pill is up now. It is asked after every pointer move and at every frame, and moves the pill up or down itself: a pointer in the band (its strip, `Zone::in_strip`) brings it, and
    /// it goes the moment the pointer is past the margin under the band (or out of the window) and nothing holds it. Nothing waits.
    pub fn settle(&mut self, moment: &Moment) -> bool {
        if moment.covered {
            self.forget();
            return false;
        }
        if !self.up {
            self.up = moment.zone.in_strip(self.at) && moment.free && !moment.pressed;
        } else if !(moment.zone.in_reach(self.at) || moment.held) {
            self.up = false;
        }
        self.up
    }

    /// A key asked for a glance at the pill (`glance.rs`): it is up now, and the rule takes it away as it takes the pointer's, once nothing holds it and the pointer is not in its reach.
    pub fn glance(&mut self) {
        self.up = true;
    }

    /// A button went down where the pointer is: a press anywhere but in the band puts the pill away at once, unless something of the pill's is open (a menu to be dismissed is not the
    /// pane's press). A press in the band stays: it is on a button, or on the head under the pill's gap, and the pill is what the pointer is over. A press in the margin under the band is
    /// on a pane, where the person is working.
    pub fn press(&mut self, moment: &Moment) {
        if self.up && !moment.held && !moment.zone.in_band(self.at) {
            self.up = false;
        }
    }

    /// The pill is put away at once: the window stopped hiding its buttons, or something covers it. Where the pointer is stays known.
    pub fn forget(&mut self) {
        self.up = false;
    }
}

/// How long the pointer has to stay in the strip before the title row of the list comes (his A1234c: «постоянно вылезает светофор»): a pointer that only crosses the top on its way elsewhere
/// brings nothing.
pub const ROW_COME_AFTER: Duration = Duration::from_millis(200);

/// How long the pointer has to stay out of the title row's reach before the row goes: a pointer that slips out and comes back keeps it.
pub const ROW_GO_AFTER: Duration = Duration::from_millis(400);

/// The short wait of the title row of the list between what the rule says and what is drawn. The rule (`Pill::settle`) answers at once; this holds the row where it is until the answer
/// has been the same for `ROW_COME_AFTER` (coming) or `ROW_GO_AFTER` (going), and an answer that changes back before then has changed nothing. The corner's pill takes no wait.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wait {
    up: bool,
    /// Since when the rule has said the other thing than what is drawn.
    since: Option<Instant>,
}

impl Wait {
    /// Whether a change is waiting to be made: the next frame is wanted to see its time out.
    pub fn waiting(&self) -> bool {
        self.since.is_some()
    }

    /// The row is `up` now and nothing waits: the first frame of a row, a glance a key asked for, a window that does not move.
    pub fn put(&mut self, up: bool) {
        self.up = up;
        self.since = None;
    }

    /// Whether the row is up at `now`, `wants` being what the rule says of the pointer at this moment.
    pub fn settle(&mut self, wants: bool, now: Instant) -> bool {
        if wants == self.up {
            self.since = None;
            return self.up;
        }
        let since = *self.since.get_or_insert(now);
        let wait = if wants { ROW_COME_AFTER } else { ROW_GO_AFTER };
        if now.saturating_duration_since(since) >= wait {
            self.put(wants);
        }
        self.up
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
            right += crate::design::rhythm::BETWEEN_PILL;
        }
        let left = right;
        let width = crate::design::rhythm::plate_width(buttons, CAPSULE);
        right += width;
        (left, width)
    });
    Shape { lights: first, buttons: second, right }
}
