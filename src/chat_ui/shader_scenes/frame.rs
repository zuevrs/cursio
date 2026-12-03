//! The numbers of one frame as a program's table holds them (the prelude's `Frame`, in the order its fields lie), and the size a frame is drawn at.

use super::clock::Tick;
use super::hand::{FLOATS as SLOT_FLOATS, SLOTS, Slot};

/// How many numbers the frame's table has: the size, the points in a pixel, the time, the step, the frame's number, the dark flag and the count (8), the four pointers (48), four rows of four numbers
/// that a scene's own table may give (16) and the size of the still picture and two of padding (4).
pub const FLOATS: usize = 76;

const POINTERS_AT: usize = 8;
const PARAMS_AT: usize = POINTERS_AT + SLOTS * SLOT_FLOATS;
const STILL_AT: usize = PARAMS_AT + 16;

/// What a frame is told of its moment.
pub struct Moment<'a> {
    /// The picture's size in points, and how many points one pixel of the frame is.
    pub points: (f32, f32),
    pub px: f32,
    pub tick: Tick,
    pub dark: bool,
    /// The pointers (`Hand::slots`), counted downward from the top as the window does, and how many of them there are.
    pub count: u32,
    pub slots: &'a [Slot; SLOTS],
    /// The scene's own numbers: none of the programs asks for any yet, and the row is there so that one can.
    pub params: &'a [f32; 16],
    /// The still picture's size in pixels.
    pub still: (f32, f32),
}

/// The table of a frame. The frame's number and the count are whole numbers, written as their bits into the place of a float. A scene is drawn the way a drawing is, with its height counted upward from the
/// lower edge, so the places of the pointers, which the window counts downward from the top, are turned over here once and the programs never need to.
pub fn pack(moment: &Moment) -> [f32; FLOATS] {
    let mut floats = [0.0f32; FLOATS];
    floats[0] = moment.points.0;
    floats[1] = moment.points.1;
    floats[2] = moment.px;
    floats[3] = moment.tick.time;
    floats[4] = moment.tick.dt;
    floats[5] = f32::from_bits(moment.tick.frame);
    floats[6] = if moment.dark { 1.0 } else { 0.0 };
    floats[7] = f32::from_bits(moment.count);
    for (index, slot) in moment.slots.iter().enumerate() {
        let at = POINTERS_AT + index * SLOT_FLOATS;
        floats[at..at + SLOT_FLOATS].copy_from_slice(slot);
        if index < moment.count as usize {
            floats[at + 1] = moment.points.1 - slot[1];
            floats[at + 3] = moment.points.1 - slot[3];
        }
    }
    floats[PARAMS_AT..PARAMS_AT + 16].copy_from_slice(moment.params);
    floats[STILL_AT] = moment.still.0;
    floats[STILL_AT + 1] = moment.still.1;
    floats
}

/// How many pixels across and down a picture of `points` is drawn at on a screen that has `density` pixels to a point: all of them, unless that is more than `most` pixels in all, and then as many as
/// keep the shape and fit (the window enlarges the picture, which for a program that draws by the pixel in points looks the same, a little softer). Never fewer than 16 each way.
pub fn fit(points: (f32, f32), density: f32, most: u32) -> (u32, u32) {
    let (mut across, mut down) = (points.0 * density, points.1 * density);
    let area = across * down;
    if area > most as f32 {
        let shrink = (most as f32 / area).sqrt();
        across *= shrink;
        down *= shrink;
    }
    ((across.round() as u32).max(16), (down.round() as u32).max(16))
}

#[cfg(test)]
mod tests;
