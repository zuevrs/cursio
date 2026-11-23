//! The film's clock: where the creature is at each moment of it, as arithmetic of one number. Nothing here knows a window, a colour or the time of day.
//!
//! The way of it is Rex Beta's launch reveal, read from its code (`b3308`, his A1065a-b): the creature drops in small and leaning, settles with a springing wobble, blinks, draws back a little as if to
//! jump, and then opens: it grows until the window shows through it all. The times are Rex's, in units of a time scale of 1.32 seconds. Where the system asked for less motion Rex's time scale is 0.8
//! and the creature does not move at all: it stands whole and the film fades out. Where Rex ends the film its code does not say, so it ends here when its last motion does.

use std::f32::consts::PI;
use std::time::Duration;

/// How many seconds one unit of the film's time is.
const UNIT: f32 = 1.32;
/// And where the system asked for less motion.
const UNIT_STILL: f32 = 0.8;

/// The creature comes in over the first of the film and is at rest by the end of this.
pub(super) const SETTLE: f32 = 0.42;
/// The blink: when it begins, how long it takes (shutting and opening again), and how much of the eye it shuts.
pub(super) const BLINK_AT: f32 = 0.44;
pub(super) const BLINK_FOR: f32 = 0.14;
const BLINK_SHUT: f32 = 0.92;
/// The draw back before the jump: when it begins, how long it takes, and how much smaller the creature is for it.
const DRAW_AT: f32 = 0.58;
const DRAW_FOR: f32 = 0.22;
const DRAW_BACK: f32 = 0.16;
/// The opening: when it begins and how long it takes. It is the last motion of the film.
pub(super) const OPEN_AT: f32 = 0.80;
const OPEN_FOR: f32 = 0.42;
/// Where a film with motion ends, in units.
pub(super) const END: f32 = OPEN_AT + OPEN_FOR;
/// Where the system asked for less motion: the film stands whole until this, and fades out over the next.
const STILL_FADE_AT: f32 = 0.5;
const STILL_FADE_FOR: f32 = 0.3;
/// Where a film that stands still ends, in units.
pub(super) const STILL_END: f32 = STILL_FADE_AT + STILL_FADE_FOR;

/// Where the creature is, and how the film looks, at one moment of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    /// How big the creature is, in times its size at rest.
    pub scale: f32,
    /// How far it leans, in degrees: a number above 0 is a lean to the right.
    pub tilt: f32,
    /// How much it is squeezed: 0 is as it is drawn, 0.05 is 5 per cent wider and 5 per cent lower.
    pub squeeze: f32,
    /// How much of the length of its eyes is open: 1 is open and a number towards 0 is a blink.
    pub eyes: f32,
    /// How much of the creature's own ink there is: it comes in at the start and goes as the window opens through it (in a film that stands still, it goes with the curtain).
    pub ink: f32,
    /// How far it has opened, from 0 to 1: above 0 the creature is a hole in the curtain that the window shows through.
    pub open: f32,
    /// How much of the curtain is left: all of it through a film with motion, and fading out in one that stands still.
    pub curtain: f32,
}

/// The smooth step of `x`: 0 at 0 and below, 1 at 1 and above, and an even S between.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// How far `t` is through the span that begins at `at` and is `long` long: 0 before it, 1 after it.
fn span(t: f32, at: f32, long: f32) -> f32 {
    ((t - at) / long).clamp(0.0, 1.0)
}

/// How many seconds a unit of the film's time is, for a film with motion or one that stands still.
pub(super) fn unit(still: bool) -> f32 {
    if still { UNIT_STILL } else { UNIT }
}

/// How long the film lasts.
pub(super) fn length(still: bool) -> Duration {
    Duration::from_secs_f32(unit(still) * if still { STILL_END } else { END })
}

/// The film at `t` units of its time. `reach` is how many times the creature must grow to hold the whole window (`scene::reach`); the film with motion ends with it that big.
pub(super) fn pose(t: f32, still: bool, reach: f32) -> Pose {
    if still {
        // The creature stands as it is and the whole film, curtain and creature, goes with one fade.
        let fade = 1.0 - smooth(span(t, STILL_FADE_AT, STILL_FADE_FOR));
        return Pose { scale: 1.0, tilt: 0.0, squeeze: 0.0, eyes: 1.0, ink: fade, open: 0.0, curtain: fade };
    }
    let settle = span(t, 0.0, SETTLE);
    // A spring that starts small and leaning back (-1), swings past its rest and comes to it (0) with the wobble dying out.
    let spring = -(1.0 - settle) * (-5.0 * settle).exp() * (3.0 * PI * settle).cos();
    let blink = 1.0 - BLINK_SHUT * (PI * span(t, BLINK_AT, BLINK_FOR)).sin();
    let draw = smooth(span(t, DRAW_AT, DRAW_FOR));
    let open = span(t, OPEN_AT, OPEN_FOR);
    // The lean and the squeeze of the draw back are gone again by the time the creature is half way open.
    let jump = draw * (1.0 - smooth(2.0 * open));
    // The size goes from what the draw back left to the reach as a ratio, and the ratio grows faster as it goes (slow to begin, fast to end).
    let low = (1.0 - DRAW_BACK * draw).ln();
    let grown = (low + (reach.max(1.0).ln() - low) * open.powf(2.2)).exp();
    Pose {
        scale: (1.0 + 0.7 * spring) * grown,
        tilt: 14.0 * spring + 5.0 * jump,
        squeeze: 0.05 * jump,
        eyes: blink,
        ink: (4.0 * settle).min(1.0) * (1.0 - smooth(open / 0.22)),
        open,
        curtain: 1.0,
    }
}
