//! The creature's life as arithmetic. A time and a seed go in and a state comes out (`state_at`), and so does when the picture next changes
//! (`next_change`), so that whoever draws the creature can sleep until then. There is no window here, no theme and no clock: the caller brings
//! the time, the seed is the pane's id, and nothing is kept between two calls, so the same time and seed always give the same state and a test
//! can ask for any minute of the creature's life without living through the ones before it.
//!
//! The creature lives by four kinds of event, each a function of the time and the seed (a hash, never a random number at draw time) and each
//! at the pace that the study `design12_mascot_empty_thread` drew them (`tools/render.py`, class `Sched`, which this ports):
//! - a blink, 0.24 s long, every 4 to 7 s (the first at 1.4 to 2.4 s), one in seven doubled after 0.34 s;
//! - a glance, 1.4 s long (0.15 s out, 1.05 s held, 0.2 s back), a few points to one side, up or down, every 12 to 20 s (the first at 5.5 to 8 s);
//! - one sway at 0.7 s, a damped turn of 10 degrees over 1.6 s, as the creature settles in;
//! - a slow turn of 30 degrees to its left or its right, 4.2 s long (1.4 s round, 1.2 s held, 1.6 s back), every 50 to 70 s (the first at 24 to 40 s).
//!
//! Between events it stands at `REST_CORNER`: eyes open, looking up and to the left, at the field. The seed is what makes two panes not blink
//! together: each gets a schedule of its own, though a person who looks for it will find a blink of one that lands near a blink of the other,
//! as two honest clocks do; what is kept is that no pane is in step with another.
//!
//! The clock is the creature's own: `seconds` is 0 when it comes on the screen and runs on while it is there. The schedule ends after a day of
//! it (`LIFE`), which keeps a walk over it short and an `f32` clock fine enough for a blink; past that the creature stands at rest and nothing is
//! due. The creature is drawn at ticks of 1/15 s (`TICKS_A_SECOND`), and `next_change` is counted in them, which is what keeps the cost of the
//! creature to some 85 frames a minute (the study counted 87 by sampling) and not to a frame for each change of a number. One difference from
//! the study's `Sched`: it doubles a blink with a chance of 0.15 and here it is one in seven, as the task of this slice says.

use super::tables::{Figure, M_DARK, M_LIGHT, MAX_POSE, Pose, STEP_DEGREES};
use crate::layout::Rect;
use std::f64::consts::TAU;

/// How many times a second the creature may be drawn: a change of the picture is shown at the next tick, never between two.
pub const TICKS_A_SECOND: u32 = 15;

/// How long the creature's schedule is, in seconds of its clock: a day. After it nothing is due.
const LIFE: f64 = 86_400.0;

/// How far ahead `next_change` looks, in seconds: more than the longest gap between two blinks (7 s) and the change that follows it.
const LOOKAHEAD: f64 = 8.0;

/// How the creature is posed at one moment: all that a painter needs to draw it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    /// The pose of the turn, `-MAX_POSE..=MAX_POSE` in steps of `STEP_DEGREES`: 0 faces the front, and a negative one has turned to the left of the
    /// picture (its eyes have gone that way).
    pub pose: i8,
    /// How open the eyes are, 1.0 open down to 0.08 at the middle of a blink, when an eye is a dash.
    pub open: f32,
    /// Where the eyes look, in points of the figure from where the pose puts them: x to the right, y down.
    pub gaze: (f32, f32),
}

/// Steps of the eyes' openness that the eye can tell apart (twelfths), and of their gaze (half points): the study's own unit for "the picture is
/// not the same", so that a change too small to be seen does not ask for a frame.
const OPEN_STEPS: f32 = 12.0;
const GAZE_STEPS: f32 = 2.0;

impl State {
    /// The state as the eye takes it: two states with the same `seen` are one picture.
    fn seen(&self) -> (i8, i32, i32, i32) {
        let step = |value: f32, per_unit: f32| (value * per_unit).round() as i32;
        (self.pose, step(self.open, OPEN_STEPS), step(self.gaze.0, GAZE_STEPS), step(self.gaze.1, GAZE_STEPS))
    }
}

/// A creature standing still: pose 0, eyes open, looking a little down. This is the study's rest frame, and what the corner's own rest
/// (`REST_CORNER`) is made from: the corner has the one of its own.
pub const REST: State = State { pose: 0, open: 1.0, gaze: (0.0, 1.5) };

/// The one still frame in the lower right corner, for scripts and reduced motion and between events: eyes open, looking up and to the left, at the
/// field.
pub const REST_CORNER: State = State { gaze: (-1.5, -1.0), ..REST };

/// Where a glance goes from the rest gaze, in points of the figure with y down, as seen from the corner: to the left, up and left, up, and up and
/// right (the field is to the left and above).
const GLANCE_TO: [(f32, f32); 4] = [(-3.0, 0.0), (-2.5, -2.0), (0.0, -2.5), (2.0, -1.5)];

/// A kind of event that comes again and again: when the first one is, and how long after one the next begins, each a range in seconds that the
/// hash draws from. The numbers are the study's.
#[derive(Clone, Copy)]
struct Rhythm {
    /// Which stream of the hash it draws from, so that two kinds of event never draw the same number.
    stream: u64,
    first: (f64, f64),
    gap: (f64, f64),
}

const BLINKS: Rhythm = Rhythm { stream: 1, first: (1.4, 2.4), gap: (4.0, 7.0) };
const GLANCES: Rhythm = Rhythm { stream: 3, first: (5.5, 8.0), gap: (12.0, 20.0) };
const TURNS: Rhythm = Rhythm { stream: 5, first: (24.0, 40.0), gap: (50.0, 70.0) };

/// The streams of what is drawn about an event rather than when it is: whether a blink is doubled, where a glance goes, which way a turn is.
const DOUBLED_STREAM: u64 = 2;
const LOOK_STREAM: u64 = 4;
const SIDE_STREAM: u64 = 6;

impl Rhythm {
    /// The starts of this kind of event in order, from the first until the creature's day is out: each is a number of the hash and the time it
    /// begins at.
    fn starts(self, seed: u64) -> impl Iterator<Item = (u64, f64)> {
        let first = lerp(self.first, draw(seed, self.stream, 0));
        std::iter::successors(Some((0, first)), move |&(i, at)| Some((i + 1, at + lerp(self.gap, draw(seed, self.stream, i + 1)))))
            .take_while(|&(_, at)| at < LIFE)
    }
}

/// How long a blink is, and its openness at moments after it began: the study's keyframes, 1 open and 0.08 shut, eased in straight lines.
const BLINK_LEN: f64 = 0.24;
const BLINK_KEYS: [(f64, f64); 7] = [(0.0, 1.0), (0.04, 0.55), (0.08, 0.08), (0.12, 0.08), (0.16, 0.45), (0.20, 0.85), (0.24, 1.0)];

/// The share of blinks, one in seven, that are followed by another, `DOUBLE_AFTER` seconds after the first began.
const DOUBLE_ODDS: f64 = 1.0 / 7.0;
const DOUBLE_AFTER: f64 = 0.34;

/// A glance and a turn both go out, hold and come back: the seconds of each, in that order.
const GLANCE: (f64, f64, f64) = (0.15, 1.05, 0.2);
const TURN: (f64, f64, f64) = (1.4, 1.2, 1.6);

/// The one sway of the creature settling in: when it begins, how long it is and how far it turns at most, in degrees.
const SWAY_AT: f64 = 0.7;
const SWAY_LEN: f64 = 1.6;
const SWAY_DEGREES: f64 = 10.0;

/// How far a turn goes, in degrees, to either side.
const TURN_DEGREES: f64 = 30.0;

/// The openness of the eyes `u` seconds after a blink began: 1 before and after it.
fn blink_open(u: f64) -> f64 {
    if u <= 0.0 || u >= BLINK_LEN {
        return 1.0;
    }
    BLINK_KEYS.windows(2).find(|keys| u <= keys[1].0).map_or(1.0, |keys| {
        let ((t0, v0), (t1, v1)) = (keys[0], keys[1]);
        v0 + (v1 - v0) * (u - t0) / (t1 - t0)
    })
}

/// An ease from 0 to 1 over the unit interval, flat at both ends.
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// How long an event that goes out, holds and comes back takes in all.
fn duration((out, held, back): (f64, f64, f64)) -> f64 {
    out + held + back
}

/// How far out such an event is `u` seconds after it began: 0 before and after it, 1 while it is held, eased on the way out and back.
fn out_held_back(u: f64, (out, held, back): (f64, f64, f64)) -> f64 {
    if !(0.0..out + held + back).contains(&u) {
        0.0
    } else if u < out {
        smooth(u / out)
    } else if u < out + held {
        1.0
    } else {
        1.0 - smooth((u - out - held) / back)
    }
}

/// The turn of the one sway, in degrees, at the time `t`: a sine that dies away over its length.
fn sway(t: f64) -> f64 {
    let u = (t - SWAY_AT) / SWAY_LEN;
    if (0.0..1.0).contains(&u) { SWAY_DEGREES * (TAU * u).sin() * (1.0 - u) } else { 0.0 }
}

/// The pose that a turn of `degrees` is nearest to.
fn pose_of(degrees: f64) -> i8 {
    (degrees / STEP_DEGREES).round().clamp(-f64::from(MAX_POSE), f64::from(MAX_POSE)) as i8
}

/// One step of a 64-bit mixing function (SplitMix64's): small, whole numbers go in, numbers that look unrelated come out.
fn mix(z: u64) -> u64 {
    let z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The `n`th number, in `0.0..1.0`, of the stream `stream` of the seed `seed`. A pane's id is small and its neighbours' ids are near it; mixing the
/// seed first is what keeps their schedules apart.
fn draw(seed: u64, stream: u64, n: u64) -> f64 {
    (mix(mix(mix(seed) ^ stream) ^ n) >> 11) as f64 / (1u64 << 53) as f64
}

/// The point `u` of the way along a range.
fn lerp((from, to): (f64, f64), u: f64) -> f64 {
    from + (to - from) * u
}

/// When each blink of the seed begins, in order: a doubled blink is two.
fn blink_starts(seed: u64) -> impl Iterator<Item = f64> {
    BLINKS.starts(seed).flat_map(move |(i, at)| {
        let again = (draw(seed, DOUBLED_STREAM, i) < DOUBLE_ODDS).then_some(at + DOUBLE_AFTER);
        std::iter::once(at).chain(again)
    })
}

/// When each glance of the seed begins, in order, and where it goes from the rest gaze.
fn glance_starts(seed: u64) -> impl Iterator<Item = (f64, (f32, f32))> {
    GLANCES.starts(seed).map(move |(i, at)| (at, GLANCE_TO[(draw(seed, LOOK_STREAM, i) * GLANCE_TO.len() as f64) as usize]))
}

/// When each turn of the seed begins, in order, and which way it goes: -1 to the left of the picture, 1 to the right.
fn turn_starts(seed: u64) -> impl Iterator<Item = (f64, f64)> {
    TURNS.starts(seed).map(move |(i, at)| (at, if draw(seed, SIDE_STREAM, i) < 0.5 { -1.0 } else { 1.0 }))
}

/// The events of a seed that can touch a stretch of time, collected in one walk over the schedule, so that a look at many moments of the
/// stretch does not walk it again for each.
struct Plan {
    blinks: Vec<f64>,
    glances: Vec<(f64, (f32, f32))>,
    turns: Vec<(f64, f64)>,
}

impl Plan {
    /// The events that are going on at some moment of `from..=to`, or begin in it.
    fn new(seed: u64, from: f64, to: f64) -> Plan {
        Plan {
            blinks: blink_starts(seed).take_while(|&at| at <= to).filter(|&at| at + BLINK_LEN > from).collect(),
            glances: glance_starts(seed).take_while(|&(at, _)| at <= to).filter(|&(at, _)| at + duration(GLANCE) > from).collect(),
            turns: turn_starts(seed).take_while(|&(at, _)| at <= to).filter(|&(at, _)| at + duration(TURN) > from).collect(),
        }
    }

    /// The state at the time `t`. The one sway is not an event of the plan: it is always the same and always at the start.
    fn state(&self, t: f64) -> State {
        let open = self.blinks.iter().fold(1.0_f64, |open, &at| open.min(blink_open(t - at)));
        let (dx, dy) = self.glances.iter().fold((0.0, 0.0), |(dx, dy), &(at, (gx, gy))| {
            let reach = out_held_back(t - at, GLANCE) as f32;
            (dx + gx * reach, dy + gy * reach)
        });
        let turned: f64 = self.turns.iter().map(|&(at, side)| side * TURN_DEGREES * out_held_back(t - at, TURN)).sum();
        State { pose: pose_of(sway(t) + turned), open: open as f32, gaze: (REST_CORNER.gaze.0 + dx, REST_CORNER.gaze.1 + dy) }
    }
}

/// The creature's state `seconds` after it came on the screen, for the pane whose id is `seed`.
pub fn state_at(seconds: f32, seed: u64) -> State {
    let t = f64::from(seconds);
    Plan::new(seed, t, t).state(t)
}

/// The first tick, strictly after `seconds`, at which the picture is not the one at `seconds`: the time to sleep until. `None` when nothing is due
/// in the next few seconds, which is only so at the end of the creature's day and for a time that is not a time (negative beyond reason, or not
/// a number): while the creature lives a blink is never more than 7 s away.
pub fn next_change(seconds: f32, seed: u64) -> Option<f32> {
    let t = f64::from(seconds);
    if t.is_nan() || t >= LIFE {
        return None;
    }
    let plan = Plan::new(seed, t, t + LOOKAHEAD);
    let now = plan.state(t).seen();
    let ticks = f64::from(TICKS_A_SECOND);
    let first = (t * ticks).floor() as i64 + 1;
    (first..)
        .map(|k| (k as f64 / ticks) as f32)
        .filter(|&at| at > seconds)
        .take_while(|&at| f64::from(at) <= t + LOOKAHEAD)
        .find(|&at| plan.state(f64::from(at)).seen() != now)
}

/// How high, how wide the creature is in the lower right corner of the pane, in points, and how far from the pane's right edge and over its foot.
/// 96 high is the size the study chose: over the field a creature of 128 is the first thing the eye goes to, and in the corner it is not.
pub const CORNER_HEIGHT: f32 = 96.0;
pub const CORNER_WIDTH: f32 = 79.0;
pub const CORNER_FROM_EDGE: f32 = 32.0;
pub const CORNER_OVER_FOOT: f32 = 44.0;

/// The box of the creature in the lower right corner of `pane`.
pub fn corner_box(pane: Rect) -> Rect {
    Rect::new(pane.right() - CORNER_FROM_EDGE - CORNER_WIDTH, pane.bottom() - CORNER_OVER_FOOT - CORNER_HEIGHT, CORNER_WIDTH, CORNER_HEIGHT)
}

/// How many points of the screen one point of the figure is when the figure fills the corner's box. The cells, the eyes and the gaze are all in
/// points of the figure, so the painter multiplies each by this.
pub fn scale(look: &Figure) -> f32 {
    CORNER_HEIGHT / look.height()
}

/// The look for the scheme: the white creature on a dark ground, the black one on a light ground.
pub fn figure(dark: bool) -> &'static Figure {
    if dark { &M_DARK } else { &M_LIGHT }
}

/// How many segments round each end of an eye's outline.
const CAP_STEPS: usize = 20;

/// How many points an eye's outline has.
pub const OUTLINE_POINTS: usize = 2 * (CAP_STEPS + 1);

/// One eye: a pill that leans, and that shuts by squashing along its own length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeShape {
    /// The middle of the eye, in points of the figure from its top left: where the pose puts it, moved by the gaze.
    pub centre: (f32, f32),
    /// The length and the width of the eye when it is open, in points of the figure: the width is narrower in a turn.
    pub length: f32,
    pub width: f32,
    /// How far the eye leans from upright, in degrees, positive to the right: the icon's eyes lean to the left, so it is negative.
    pub lean: f32,
    /// How open it is: 1.0 is the pill as it is; less squashes the pill along its length, and at 0.08 it is a dash.
    pub open: f32,
}

impl EyeShape {
    /// The outline of the eye, going round it, in points of the figure: the pill with each end a half circle, every point of it moved toward
    /// the middle along the eye's length by `open` (so the ends flatten as the eye shuts). The painter fills it with the ground's colour.
    pub fn outline(&self) -> [(f32, f32); OUTLINE_POINTS] {
        let lean = self.lean.to_radians();
        let (along, across) = ((lean.sin(), -lean.cos()), (lean.cos(), lean.sin()));
        let (half_width, half_length) = (self.width / 2.0, self.length / 2.0);
        let straight = (half_length - half_width).max(0.0);
        std::array::from_fn(|k| {
            let (step, upper) = if k <= CAP_STEPS { (k, true) } else { (k - CAP_STEPS - 1, false) };
            let angle = std::f32::consts::PI * step as f32 / CAP_STEPS as f32;
            let (x, y) = (angle.cos() * half_width, angle.sin() * half_width);
            let (side, reach) = if upper { (x, straight + y) } else { (-x, -straight - y) };
            let reach = reach * self.open;
            (self.centre.0 + reach * along.0 + side * across.0, self.centre.1 + reach * along.1 + side * across.1)
        })
    }
}

/// The two eyes of the creature in `state`: where `pose` puts them, moved by the gaze, as wide as `pose` makes them and as open as the state
/// says. `pose` is the table's entry for `state.pose` (`look.pose(state.pose)`): the painter has it in hand for the cells, so it is not looked up
/// twice, and a pose that is not the state's is a mistake of the caller that a debug build says so about.
pub fn eye_shape(look: &Figure, pose: &Pose, state: State) -> [EyeShape; 2] {
    debug_assert!(std::ptr::eq(pose, look.pose(state.pose)), "the pose given is not the state's pose {}", state.pose);
    pose.eyes.map(|(x, y)| EyeShape {
        centre: (x + state.gaze.0, y + state.gaze.1),
        length: look.eye_len,
        width: look.eye_wid * pose.wscale,
        lean: look.lean,
        open: state.open,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32, within: f32) -> bool {
        (a - b).abs() <= within
    }

    /// Every event of a seed that begins in its first `until` seconds, as the time it begins and the time it is over: the blinks (a doubled one
    /// is two), the glances, the turns and the one sway.
    fn event_windows(seed: u64, until: f64) -> Vec<(f64, f64)> {
        let blinks = blink_starts(seed).take_while(|&at| at < until).map(|at| (at, at + BLINK_LEN));
        let glances = glance_starts(seed).take_while(|&(at, _)| at < until).map(|(at, _)| (at, at + duration(GLANCE)));
        let turns = turn_starts(seed).take_while(|&(at, _)| at < until).map(|(at, _)| (at, at + duration(TURN)));
        blinks.chain(glances).chain(turns).chain([(SWAY_AT, SWAY_AT + SWAY_LEN)]).collect()
    }

    #[test]
    fn the_same_time_and_seed_always_give_the_same_state_whatever_was_asked_before() {
        for seed in [0, 1, 7, u64::MAX] {
            for step in 0..3_000 {
                let t = step as f32 * 0.041;
                assert_eq!(state_at(t, seed), state_at(t, seed), "seed {seed} at {t}");
            }
        }
        let late = state_at(31.5, 7);
        let _ = state_at(2.0, 7);
        let _ = state_at(900.0, 7);
        assert_eq!(state_at(31.5, 7), late, "nothing is kept between two calls");
    }

    #[test]
    fn the_two_rest_frames_are_the_ones_the_study_drew() {
        assert_eq!(REST, State { pose: 0, open: 1.0, gaze: (0.0, 1.5) }, "over the field: eyes open, looking a little down");
        assert_eq!(REST_CORNER, State { pose: 0, open: 1.0, gaze: (-1.5, -1.0) }, "in the corner: eyes open, looking up and to the left, at the field");
    }

    #[test]
    fn every_state_stays_inside_its_ranges() {
        for seed in 0..8 {
            let plan = Plan::new(seed, 0.0, 120.0);
            for step in 0..12_000 {
                let state = plan.state(f64::from(step) * 0.01);
                assert!((-MAX_POSE..=MAX_POSE).contains(&state.pose), "{state:?}");
                assert!((0.08..=1.0).contains(&state.open), "{state:?}");
                let (dx, dy) = (state.gaze.0 - REST_CORNER.gaze.0, state.gaze.1 - REST_CORNER.gaze.1);
                assert!(dx.hypot(dy) <= 4.0, "{state:?} looks more than 4 points from where it rests");
            }
        }
    }

    #[test]
    fn a_blink_begins_at_its_time_is_shut_at_80_and_120_ms_and_is_open_again_at_240() {
        let at = blink_starts(3).next().expect("a first blink");
        assert!((1.4..2.4).contains(&at), "the first blink is at {at}");
        let open = |after: f64| state_at((at + after) as f32, 3).open;
        assert_eq!(open(-0.01), 1.0, "the eyes are open before it");
        assert!(close(open(0.04), 0.55, 0.01), "a little over half open at 40 ms: {}", open(0.04));
        assert!(open(0.08) <= 0.1 && open(0.12) <= 0.1, "shut at 80 and at 120 ms: {} and {}", open(0.08), open(0.12));
        assert!(close(open(0.16), 0.45, 0.01) && close(open(0.20), 0.85, 0.01), "opening again at 160 and 200 ms");
        assert!(open(0.24) >= 0.999, "open again at 240 ms: {}", open(0.24));
        assert_eq!(open(0.30), 1.0, "and open after it");
    }

    #[test]
    fn a_glance_goes_out_in_150_ms_holds_for_a_second_and_comes_back_in_200_ms() {
        for seed in 0..6 {
            let (at, to) = glance_starts(seed).next().expect("a first glance");
            assert!((5.5..8.0).contains(&at), "the first glance is at {at}");
            let gaze = |after: f64| state_at((at + after) as f32, seed).gaze;
            let rest = REST_CORNER.gaze;
            let at_most = |after: f64, reach: f32| {
                let (x, y) = gaze(after);
                close(x, rest.0 + to.0 * reach, 1e-3) && close(y, rest.1 + to.1 * reach, 1e-3)
            };
            assert_eq!(gaze(-0.01), rest, "it looks where it rests before it");
            assert!(at_most(0.075, 0.5), "half way out at 75 ms: {:?}", gaze(0.075));
            assert!(at_most(0.5, 1.0) && at_most(1.15, 1.0), "held from 150 ms to 1.2 s: {:?} then {:?}", gaze(0.5), gaze(1.15));
            assert!(at_most(1.3, 0.5), "half way back at 1.3 s: {:?}", gaze(1.3));
            assert_eq!(gaze(1.41), rest, "and at rest again after 1.4 s");
        }
    }

    #[test]
    fn the_sway_comes_once_at_0_7_seconds_and_dies_away() {
        let pose = |t: f32| state_at(t, 5).pose;
        assert_eq!(pose(0.5), 0, "it stands still before the sway");
        assert_eq!(pose(1.18), 1, "a third of the way round, 6.7 degrees, is pose 1");
        assert_eq!(pose(1.5), 0, "it passes the front in the middle of the sway");
        assert_eq!(pose(1.82), -1, "and swings back past it");
        assert_eq!(pose(2.4), 0, "and has settled by 2.3 s");
        let reach = (70..230).map(|hundredths| pose(hundredths as f32 / 100.0).abs()).max();
        assert_eq!(reach, Some(2), "10 degrees damped: it never gets past pose 2");
    }

    #[test]
    fn a_turn_starts_at_pose_0_reaches_5_or_6_and_comes_back_to_0_either_way() {
        let mut sides = [false; 2];
        for seed in 0..12 {
            let (at, side) = turn_starts(seed).next().expect("a first turn");
            assert!((24.0..40.0).contains(&at), "the first turn is at {at}");
            let pose = |after: f64| state_at((at + after) as f32, seed).pose;
            assert_eq!((pose(-0.1), pose(0.0)), (0, 0), "seed {seed}: it starts from the front");
            let held = pose(2.0);
            assert!(held.abs() >= 5 && f64::from(held).signum() == side, "seed {seed}: held at pose {held} for a turn that goes {side}");
            assert_eq!(pose(4.3), 0, "seed {seed}: it is back at the front after 4.2 s");
            let path: Vec<i8> = (0..430).map(|hundredths| pose(f64::from(hundredths) * 0.01)).collect();
            assert!(path.windows(2).all(|pair| (pair[1] - pair[0]).abs() <= 1), "seed {seed}: it goes round one pose at a time: {path:?}");
            assert_eq!(path.iter().map(|pose| pose.abs()).max(), Some(6), "seed {seed}: the whole 30 degrees");
            sides[usize::from(side > 0.0)] = true;
        }
        assert_eq!(sides, [true, true], "it turns to the left and to the right");
    }

    #[test]
    fn events_come_as_often_as_the_study_drew_them() {
        let within = |rhythm: Rhythm, seed: u64, first: (f64, f64), gap: (f64, f64), count: (usize, usize)| {
            let starts: Vec<f64> = rhythm.starts(seed).map(|(_, at)| at).take_while(|&at| at < 3_600.0).collect();
            assert!((first.0..=first.1).contains(&starts[0]), "the first is at {}", starts[0]);
            assert!(starts.windows(2).all(|pair| (gap.0..=gap.1).contains(&(pair[1] - pair[0]))), "a gap is out of {gap:?}");
            assert!((count.0..=count.1).contains(&starts.len()), "{} in an hour, wanted {count:?}", starts.len());
        };
        for seed in [0, 7, 99] {
            within(BLINKS, seed, (1.4, 2.4), (4.0, 7.0), (620, 690));
            within(GLANCES, seed, (5.5, 8.0), (12.0, 20.0), (210, 240));
            within(TURNS, seed, (24.0, 40.0), (50.0, 70.0), (55, 65));
        }
    }

    #[test]
    fn one_blink_in_seven_is_doubled_after_034_seconds() {
        for seed in [2, 11] {
            let parents = BLINKS.starts(seed).take_while(|&(_, at)| at < 3_600.0).count();
            let all: Vec<f64> = blink_starts(seed).take_while(|&at| at < 3_600.0).collect();
            let doubles: Vec<f64> = all.windows(2).filter(|pair| pair[1] - pair[0] < 1.0).map(|pair| pair[1] - pair[0]).collect();
            assert!(doubles.iter().all(|gap| (gap - 0.34).abs() < 1e-9), "a doubled blink comes 0.34 s after the first: {doubles:?}");
            let share = doubles.len() as f64 / parents as f64;
            assert!((0.10..0.19).contains(&share), "seed {seed}: {} of {parents} blinks doubled", doubles.len());
        }
    }

    #[test]
    fn between_events_the_creature_stands_at_the_rest_frame_of_its_corner() {
        let mut quiet = 0;
        for seed in 0..10 {
            let events = event_windows(seed, 130.0);
            for step in 0..2_600 {
                let t = f64::from(step) * 0.05;
                if events.iter().any(|&(from, to)| from <= t && t < to) {
                    continue;
                }
                quiet += 1;
                assert_eq!(state_at(t as f32, seed), REST_CORNER, "seed {seed} at {t} with no event going on");
            }
        }
        assert!(quiet > 20_000, "most of its time is quiet: {quiet} of 26,000 moments");
    }

    #[test]
    fn next_change_is_a_tick_after_the_time_it_is_asked_at_and_never_at_it() {
        let on_a_tick = |t: f32| (t * TICKS_A_SECOND as f32 - (t * TICKS_A_SECOND as f32).round()).abs() < 2e-3;
        for seed in 0..4 {
            for step in 0..3_000 {
                let t = step as f32 * 0.0413;
                let next = next_change(t, seed).expect("while the creature lives a blink is never 7 s away");
                assert!(next > t, "seed {seed}: {next} is not after {t}");
                assert!(next - t < 7.2, "seed {seed}: from {t} the next change is {next}, over a blink's gap away");
                assert!(on_a_tick(next), "{next} is not a tick of 1/15 s");
            }
        }
        // Asked on a tick, as a caller is that wakes at the time it was given, or the least bit either side of one, it still names a time that is
        // after. Every tick of the first minute is tried: the f32 of a tick is rounded up or down, and it is the ones rounded down that need it.
        for k in 1..=900u32 {
            let tick = (f64::from(k) / f64::from(TICKS_A_SECOND)) as f32;
            for t in [tick, f32::from_bits(tick.to_bits() - 1), f32::from_bits(tick.to_bits() + 1)] {
                assert!(next_change(t, 7).is_some_and(|next| next > t), "asked at {t}, tick {k}");
            }
        }
    }

    /// The times at which a walk by `next_change` draws, from `from` for a minute: the first is `from` itself. A walk that does not move on is
    /// a failure here and not a loop that never ends.
    fn frames_of_a_minute(seed: u64, from: f32) -> Vec<f32> {
        let mut frames = vec![from];
        while let Some(next) = next_change(frames[frames.len() - 1], seed) {
            if next >= from + 60.0 {
                break;
            }
            assert!(next > frames[frames.len() - 1], "seed {seed}: {next} comes after {}", frames[frames.len() - 1]);
            assert!(frames.len() < 5_000, "seed {seed}: a minute of more than 5,000 frames");
            frames.push(next);
        }
        frames
    }

    #[test]
    fn walking_by_next_change_visits_exactly_the_ticks_at_which_the_picture_changes() {
        let ticks = f64::from(TICKS_A_SECOND);
        for seed in [7, 8] {
            let frames = frames_of_a_minute(seed, 30.0);
            for pair in frames.windows(2) {
                let (before, after) = (state_at(pair[0], seed).seen(), state_at(pair[1], seed).seen());
                assert_ne!(before, after, "seed {seed}: the tick at {} does not change the picture", pair[1]);
                let first = (f64::from(pair[0]) * ticks).floor() as i64 + 1;
                for k in first.. {
                    let tick = (k as f64 / ticks) as f32;
                    if tick >= pair[1] {
                        break;
                    }
                    assert!(tick <= pair[0] || state_at(tick, seed).seen() == before, "seed {seed}: the tick at {tick} between {} and {} changes the picture", pair[0], pair[1]);
                }
            }
        }
    }

    #[test]
    fn a_minute_walked_by_next_change_draws_at_most_100_frames_at_15_ticks_a_second() {
        for seed in 0..20 {
            let frames = frames_of_a_minute(seed, 30.0).len();
            assert!((50..=100).contains(&frames), "seed {seed}: {frames} frames in the minute from 30 s");
        }
        // Not every minute is so quiet: a minute with two turns in it, or a run of doubled blinks, can pass 100. What is kept is the average.
        let minutes: Vec<usize> = (0..40).flat_map(|seed| (0..5).map(move |m| frames_of_a_minute(seed, 30.0 + 60.0 * m as f32).len())).collect();
        let mean = minutes.iter().sum::<usize>() as f64 / minutes.len() as f64;
        assert!((75.0..=95.0).contains(&mean), "the study counted 87 a minute by sampling; this is {mean:.1} over {} minutes", minutes.len());
    }

    #[test]
    fn nothing_is_due_after_the_creatures_day_and_for_a_time_that_is_no_time() {
        for gone in [LIFE as f32 + 100.0, f32::INFINITY, f32::NAN, -100.0] {
            assert_eq!(next_change(gone, 1), None, "at {gone}");
            assert_eq!(state_at(gone, 1), REST_CORNER, "at {gone} the creature stands at rest");
        }
        assert!(next_change(0.0, 1).is_some(), "a creature that has just come on has a blink ahead of it");
        assert!(next_change(LIFE as f32 - 100.0, 1).is_some(), "and still has one 100 s before its day is out");
    }

    #[test]
    fn nothing_is_due_once_the_last_event_of_the_day_is_over() {
        for seed in [1, 2] {
            let last_blink = blink_starts(seed).last().expect("blinks") + BLINK_LEN;
            let last_glance = glance_starts(seed).last().expect("glances").0 + duration(GLANCE);
            let last_turn = turn_starts(seed).last().expect("turns").0 + duration(TURN);
            let over = last_blink.max(last_glance).max(last_turn) as f32 + 0.1;
            assert!(f64::from(over) < LIFE + 5.0, "seed {seed}: the last event ends at {over}");
            assert_eq!(next_change(over, seed), None, "seed {seed}: nothing is due at {over}");
            assert_eq!(state_at(over, seed), REST_CORNER, "seed {seed}: the creature is at rest at {over}");
        }
    }

    #[test]
    fn two_panes_do_not_blink_in_step() {
        let panes: Vec<Vec<f64>> = (1..=10).map(|seed| blink_starts(seed).take_while(|&at| at < 60.0).collect()).collect();
        let tick = 1.0 / f64::from(TICKS_A_SECOND);
        for (a, first) in panes.iter().enumerate() {
            for (b, second) in panes.iter().enumerate().skip(a + 1) {
                assert!(first.iter().all(|x| second.iter().all(|y| x != y)), "panes {} and {} blink at the very same instant", a + 1, b + 1);
                let together = first.iter().filter(|&&x| second.iter().any(|&y| (x - y).abs() < tick)).count();
                assert!(together * 3 <= first.len(), "panes {} and {}: {together} of {} blinks begin within a tick of the other's", a + 1, b + 1, first.len());
            }
        }
    }

    #[test]
    fn the_schedule_of_seed_7_is_what_it_was_made_as() {
        // Pinned, and the same numbers come out of the study's second implementation in Python (`proto.py` of the run): a change of the hash moves
        // when every blink of every pane is, and so the scripts and the pictures that wait for one.
        let blinks: Vec<f64> = blink_starts(7).take(3).collect();
        for (got, wanted) in blinks.iter().zip([1.837756, 8.208, 12.476]) {
            assert!((got - wanted).abs() < 1e-3, "blinks of seed 7: {blinks:?}");
        }
        assert!((glance_starts(7).next().expect("a glance").0 - 7.024).abs() < 1e-3);
        assert!((turn_starts(7).next().expect("a turn").0 - 32.717).abs() < 1e-3);
    }

    #[test]
    fn the_corner_box_is_96_high_and_79_wide_32_from_the_right_edge_and_44_over_the_foot() {
        for pane in [Rect::new(100.0, 40.0, 1_340.0, 860.0), Rect::new(0.0, 0.0, 410.0, 900.0), Rect::new(10.0, 10.0, 1_440.0, 400.0)] {
            let at = corner_box(pane);
            assert_eq!((at.w, at.h), (79.0, 96.0), "the box of the creature");
            assert_eq!((pane.right() - at.right(), pane.bottom() - at.bottom()), (32.0, 44.0), "{pane:?}: 32 from the right edge and 44 over the foot");
        }
        // The figure fills the box, whichever look it is: the box is 79 wide because 105 by 127.5 at 96 high is 79.06.
        for dark in [false, true] {
            let look = figure(dark);
            assert!(close(look.height() * scale(look), CORNER_HEIGHT, 1e-3), "{dark}");
            assert!(close(look.width() * scale(look), CORNER_WIDTH, 0.1), "{dark}: {}", look.width() * scale(look));
        }
    }

    #[test]
    fn the_look_is_by_the_family_of_the_scheme() {
        // Mended to the new pair's lean (`build173_mascot_matte_everywhere`): the matte creature's eyes lean 8 degrees to the left in both looks (the
        // glossy masters read -12.96 white and -14.21 black), so the lean no longer tells the looks apart and the front pose's left eye does.
        assert_eq!((figure(true).lean, figure(true).pose(0).eyes[0]), (-8.0, (36.87, 64.19)), "the white creature takes the dark schemes");
        assert_eq!((figure(false).lean, figure(false).pose(0).eyes[0]), (-8.0, (35.40, 63.35)), "the black creature takes the light ones");
    }

    #[test]
    fn the_eyes_stand_where_the_pose_puts_them_moved_by_the_gaze_and_as_wide_as_the_pose_makes_them() {
        let look = figure(true);
        let (pose, state) = (look.pose(3), State { pose: 3, open: 0.5, gaze: (-1.5, -1.0) });
        for (eye, &(x, y)) in eye_shape(look, pose, state).iter().zip(&pose.eyes) {
            assert_eq!(eye.centre, (x - 1.5, y - 1.0), "where the pose puts it, moved by the gaze");
            assert_eq!((eye.length, eye.lean, eye.open), (look.eye_len, look.lean, 0.5));
            assert_eq!(eye.width, look.eye_wid * pose.wscale, "as wide as the pose makes it");
        }
        // The front pose of the white creature at rest in the corner, from the numbers of the table.
        let [left, right] = eye_shape(look, look.pose(REST_CORNER.pose), REST_CORNER);
        assert!(close(left.centre.0, 36.87 - 1.5, 1e-3) && close(left.centre.1, 64.19 - 1.0, 1e-3), "{left:?}");
        assert!(close(right.centre.0, 61.49 - 1.5, 1e-3) && close(right.centre.1, 58.41 - 1.0, 1e-3), "{right:?}");
        // Mended to the new pair's eye (`build173_mascot_matte_everywhere`): 10.41 wide before the pose's 1.009 makes it 10.50, and 23.30 long (it was
        // 10.97 and 25.28 from the glossy white master).
        assert!(close(left.width, 10.41 * 1.009, 1e-2) && close(left.length, 23.30, 1e-3), "{left:?}");
    }

    /// The eyes of the matte pair (`build173_mascot_matte_everywhere`): the landing draws each as a pill 48 wide and 106 long on a figure 480 wide and
    /// 580 high, leaning 8 degrees to the left, the white creature's and the black one's alike. This figure is 105 by 127.5 points, so a pill is 10.50
    /// across and 23.30 long in it. The dark look's front pose is drawn 1.009 as wide as its `eye_wid` (the table's own `wscale`), so its `eye_wid` is a
    /// hair under 10.50; what is seen at the front is the same in both looks. Only the eyes' three numbers are the new pair's: the cells and the places
    /// of the eyes are the glossy masters' output still (`tables.rs` says so).
    #[test]
    fn the_eyes_at_the_front_are_48_by_106_on_a_figure_480_by_580_leaning_8_degrees_to_the_left_in_both_looks() {
        for dark in [false, true] {
            let look = figure(dark);
            assert_eq!((look.rows, look.cols, look.poses.len()), (51, 42, 13), "dark {dark}: the table is 13 poses of 51 rows of 42 cells");
            assert_eq!((look.width(), look.height()), (105.0, 127.5), "dark {dark}: the figure the eyes are measured against");
            for eye in eye_shape(look, look.pose(0), REST) {
                assert!(close(eye.length, 106.0 / 580.0 * look.height(), 0.01), "dark {dark}: an eye is {} long", eye.length);
                assert!(close(eye.width, 48.0 / 480.0 * look.width(), 0.01), "dark {dark}: an eye is {} across", eye.width);
                assert_eq!(eye.lean, -8.0, "dark {dark}: the top of an eye leans to the left by 8 degrees");
            }
        }
    }

    /// How far an eye's outline reaches along the eye's own length and across it, as (along, across).
    fn extent(eye: &EyeShape) -> (f32, f32) {
        let lean = eye.lean.to_radians();
        let (along, across) = ((lean.sin(), -lean.cos()), (lean.cos(), lean.sin()));
        let (mut a, mut b) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
        for (x, y) in eye.outline() {
            let (dx, dy) = (x - eye.centre.0, y - eye.centre.1);
            let (p, q) = (dx * along.0 + dy * along.1, dx * across.0 + dy * across.1);
            (a, b) = ((a.0.min(p), a.1.max(p)), (b.0.min(q), b.1.max(q)));
        }
        (a.1 - a.0, b.1 - b.0)
    }

    #[test]
    fn an_open_eye_is_as_long_as_the_figure_says_and_a_shut_one_is_a_dash_of_the_same_width() {
        for dark in [false, true] {
            let look = figure(dark);
            for pose in -MAX_POSE..=MAX_POSE {
                let open = eye_shape(look, look.pose(pose), State { pose, open: 1.0, gaze: (0.0, 0.0) });
                let shut = eye_shape(look, look.pose(pose), State { pose, open: 0.08, gaze: (0.0, 0.0) });
                for (open, shut) in open.iter().zip(&shut) {
                    let (long, wide) = extent(open);
                    assert!(close(long, open.length, 0.01) && close(wide, open.width, 0.01), "open: {long} x {wide} against {} x {}", open.length, open.width);
                    let (thick, across) = extent(shut);
                    assert!(thick <= 3.0 && close(thick, open.length * 0.08, 0.01), "a shut eye is {thick} points thick");
                    assert!(close(across, open.width, 0.01), "and as wide as it was: {across}");
                }
            }
        }
    }

    /// The area an eye's outline holds, by the shoelace sum, taken about the eye's middle so that no big coordinate eats the digits.
    fn area(eye: &EyeShape) -> f32 {
        let points = eye.outline().map(|(x, y)| (x - eye.centre.0, y - eye.centre.1));
        let twice: f32 = (0..points.len()).map(|k| {
            let (a, b) = (points[k], points[(k + 1) % points.len()]);
            a.0 * b.1 - b.0 * a.1
        }).sum();
        twice.abs() / 2.0
    }

    #[test]
    fn the_outline_goes_round_the_eye_once_and_shuts_by_squashing_its_length() {
        for dark in [false, true] {
            let look = figure(dark);
            let eye = eye_shape(look, look.pose(0), State { pose: 0, open: 1.0, gaze: (0.0, 0.0) })[0];
            let (half, straight) = (eye.width / 2.0, (eye.length - eye.width) / 2.0);
            let pill = 4.0 * half * straight + std::f32::consts::PI * half * half;
            let open = area(&eye);
            assert!((open - pill).abs() < pill * 0.01, "dark {dark}: the outline holds {open} where the pill is {pill}; one that crosses itself holds less");
            for squash in [0.55, 0.08] {
                let shut = area(&EyeShape { open: squash, ..eye });
                assert!((shut - open * squash).abs() < open * squash * 1e-3, "dark {dark}: at {squash} open it holds {shut}, not {squash} of {open}");
            }
        }
    }

    #[test]
    fn the_eyes_lean_to_the_left_as_the_icons_do() {
        let look = figure(false);
        let [eye, _] = eye_shape(look, look.pose(0), REST_CORNER);
        let top = eye.outline().into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).expect("an outline");
        assert!(top.0 < eye.centre.0, "the top of the eye is left of its middle: {top:?} against {:?}", eye.centre);
    }
}
