//! What the words of the Thread are read against, for the layers that are PARTS of a drawing (`SceneLayer::is_part`: a frame of the canvas, or carried by another layer).
//!
//! A picture that is the whole canvas is read in sixteen blocks across and twelve down (`tones_of`), each block a part of the canvas, and a bright thing in it counts for what it covers of its block. A part is
//! a crop of the drawing: a flipper, a leaf, a flake of snow is a picture of its own that is nothing but the bright thing, so read in blocks of its own it would be as bright as it is and as big as a block
//! whatever it covers of the canvas, and a scene of sixty parts was held back to a third of what the same drawing is as one picture (a night reef as dark as a cellar). Here each part is laid on the canvas
//! at the place of its frame and read in the blocks of the CANVAS, at a point for every sixteenth of a block (the same eye as `tones_of`), with what it covers of each. Each part is a place of its own, as each
//! whole picture is: parts that lie over one another are not added up, which is what the scenes of the pack before were held to.

use super::{BLOCKS, READ_ACROSS};
use gpui_kit::{Hsla, Rgba};

/// The least that a block of the canvas must be covered for it to be a place: the same as for a picture that is the whole canvas.
const MIN_COVER: f32 = 0.02;

/// One part: its pixels as the window holds them (`bgra`: blue, green, red and alpha, the colour not multiplied by the alpha), their size, and the frame the picture lies in on the canvas
/// (`[x, y, width, height]`, shares of the canvas's width and height).
pub struct Part<'a> {
    pub bgra: &'a [u8],
    pub width: usize,
    pub height: usize,
    pub frame: [f32; 4],
}

/// The colours that `parts` have, a block of the canvas at a time (`BLOCKS`): for each part, each block that it covers by as much as a place is (`MIN_COVER`) is one colour, the mean of what the part shows
/// there, with its alpha how much of the block the part covers. A part that has no size, no pixels or no frame that is a number lies over nothing.
#[cfg(test)]
pub fn tones_of_parts(parts: &[Part<'_>]) -> Vec<Hsla> {
    blocks_of_parts(parts).into_iter().map(|(_, tone)| tone).collect()
}

/// The same places as `tones_of_parts`, each with the column of the canvas's blocks it lies in (0 up to `BLOCKS.0`): the words stand in a column of the room, and the veil is measured on the
/// blocks of that column and no others (`scene_veil`).
pub fn blocks_of_parts(parts: &[Part<'_>]) -> Vec<(usize, Hsla)> {
    let (cols, rows) = BLOCKS;
    let mut tones = Vec::new();
    // What one part has in each block: the colour multiplied by the alpha, and the alpha, summed over the points of the block.
    let mut sums = vec![[0.0f32; 4]; cols * rows];
    for part in parts {
        sums.fill([0.0; 4]);
        read(part, &mut sums);
        for (at, sum) in sums.iter().enumerate() {
            let cover = sum[3] / (READ_ACROSS * READ_ACROSS) as f32;
            if sum[3] <= 0.0 || cover < MIN_COVER {
                continue;
            }
            tones.push((at % cols, Rgba { r: sum[0] / sum[3], g: sum[1] / sum[3], b: sum[2] / sum[3], a: cover }.into()));
        }
    }
    tones
}

/// Reads one part over the points of the canvas that lie in its frame: each point takes the pixel of the part that is under it and adds it to its block.
fn read(part: &Part<'_>, sums: &mut [[f32; 4]]) {
    let [left, top, wide, high] = part.frame;
    let (width, height) = (part.width, part.height);
    let size = width.checked_mul(height).and_then(|pixels| pixels.checked_mul(4));
    if width == 0 || height == 0 || size.is_none_or(|size| part.bgra.len() < size) || ![left, top, wide, high].iter().all(|number| number.is_finite()) || wide <= 0.0 || high <= 0.0 {
        return;
    }
    let (cols, rows) = BLOCKS;
    let (across, down) = (cols * READ_ACROSS, rows * READ_ACROSS);
    // The points whose middle lies in the frame, within the canvas.
    let span = |from: f32, length: f32, points: usize| {
        let first = (from * points as f32 - 0.5).ceil().clamp(0.0, points as f32) as usize;
        let last = ((from + length) * points as f32 - 0.5).ceil().clamp(0.0, points as f32) as usize;
        first..last.max(first)
    };
    for y in span(top, high, down) {
        let row = ((((y as f32 + 0.5) / down as f32 - top) / high * height as f32) as usize).min(height - 1);
        for x in span(left, wide, across) {
            let column = ((((x as f32 + 0.5) / across as f32 - left) / wide * width as f32) as usize).min(width - 1);
            let at = (row * width + column) * 4;
            let own = f32::from(part.bgra[at + 3]) / 255.0;
            if own <= 0.0 {
                continue;
            }
            let sum = &mut sums[(y / READ_ACROSS) * cols + x / READ_ACROSS];
            sum[0] += f32::from(part.bgra[at + 2]) / 255.0 * own;
            sum[1] += f32::from(part.bgra[at + 1]) / 255.0 * own;
            sum[2] += f32::from(part.bgra[at]) / 255.0 * own;
            sum[3] += own;
        }
    }
}

#[cfg(test)]
#[path = "scene_tones_tests.rs"]
mod tests;
