//! The glow behind a cursor (`cursor_glow`, off unless it is asked for): a soft light in the cursor's own colour that stands round a cursor that is drawn
//! filled, and a short brightening of it when the keyboard comes to the pane. It is arithmetic of a time, so that the numbers are pinned by tests that need no
//! window; `element.rs` paints what `Cursor::glow_at` hands it with the window's own drop shadow (`Window::paint_drop_shadows`: no shader of ours), over
//! the page and under the text, and the cursor's one task asks for a frame only while the flash is still seen. The steady glow is no motion and stays where
//! motion is not wanted; the flash is motion and is left out there.

use super::FRAME;
use crate::design::motion::Curve;
use std::time::Duration;

/// How soft the edge of the steady glow is, in points: the blur of its shadow. A glow that reaches far past a cell smudges the letters round the cursor, and
/// one that reaches less than a few points is an outline and not a light.
pub const BLUR: f32 = 8.0;

/// How far the steady glow grows the rectangle that its light comes from, in points. The shadow of a rectangle as narrow as a cell is faint at its edge (a blur
/// wider than half the cell leaves less than half of the colour there), and a few points of spread are what make it a light that is seen on a dark page and on a light one.
pub const SPREAD: f32 = 3.0;

/// How much of the cursor's colour the steady glow is laid on the page with (the colour's own opacity, that of the blink, is on top of it): nearly all of it, and
/// the rest is what the flash adds at its first frame.
pub const STRENGTH: f32 = 0.9;

/// How long the flash is seen after the keyboard came: the glow begins at its brightest and is the steady one again at the end, going at once and gently at the
/// end (the way things leave on), so that the last frame is no step. Half a second is long enough to be seen at a glance and short enough not to be waited for.
pub const FLASH: Duration = Duration::from_millis(520);

/// What the flash adds to the blur of the glow at its first frame, and how far it grows the rectangle that the glow comes from (the spread of the shadow),
/// both in points. A flash is a wider light than the steady glow and not only a brighter one, which is what the eye takes for an arrival.
pub const FLASH_BLUR: f32 = 7.0;
pub const FLASH_SPREAD: f32 = 4.0;

/// How far past the rectangle it comes from the light of a shadow reaches, in blurs: the window draws a blur of `b` points out to `3 b` (`Shine::reach`).
pub const REACH: f32 = 3.0;

/// One glow as a frame draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shine {
    /// How much of the cursor's colour the glow is laid on the page with.
    pub strength: f32,
    /// The blur of the shadow, and how far its rectangle is grown, in points.
    pub blur: f32,
    pub spread: f32,
}

impl Shine {
    /// How far the light stands out from the rectangle that the glow is of, in points: the grown rectangle and the reach of the blur round it.
    pub fn reach(&self) -> f32 {
        self.spread + REACH * self.blur
    }
}

/// How much of the flash is left `age` after it began: all of it at the first frame and none from `FLASH` on.
pub fn flash_left(age: Duration) -> f32 {
    1.0 - Curve::EASE_OUT.at(age.as_secs_f32() / FLASH.as_secs_f32())
}

/// The glow `age` after the keyboard came to the pane, or the steady glow where there is no flash (`None`).
pub fn shine(age: Option<Duration>) -> Shine {
    let left = age.map_or(0.0, flash_left);
    Shine { strength: STRENGTH + (1.0 - STRENGTH) * left, blur: BLUR + FLASH_BLUR * left, spread: SPREAD + FLASH_SPREAD * left }
}

/// How long it is from `age` to the next frame of a flash that is fading: the steps of `FRAME` counted from its start, and its end at `FLASH`, so that the
/// last frame is the one that is the steady glow. None once it is over: a flash that has run out asks for nothing.
///
/// The steps are fixed by the start of the flash, never by the time of the frame that asks: a frame that the window draws for another reason asks for the
/// same next time as the one before it, so it moves no timer and adds no frame (as the trail's `next_frame` does).
pub fn next_frame(age: Duration) -> Option<Duration> {
    if age >= FLASH {
        return None;
    }
    let steps = age.as_nanos() / FRAME.as_nanos() + 1;
    let step = Duration::from_nanos((steps * FRAME.as_nanos()) as u64);
    Some(step.min(FLASH) - age)
}
