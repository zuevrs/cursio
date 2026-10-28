//! The pixel creature that is Claude's handle (`build86_effort_like_the_video`, e1; the owner's "давай зверьком", 2026-10-27), as the post's video draws it: a
//! little figure of square cells with two dark eyes, a long arm across its middle and four legs. This file is the arithmetic of where its cells go and how it
//! smears while it is carried; nothing here knows a window or a clock, so every number is pinned by a test, and `paint` only draws what it says.
//!
//! THE PICTURE is data of the look (`vendors::effort_look::Sprite`: rows of bits), not code of the painter, so that another agent's handle may be a picture too.
//!
//! THE CELLS are whole device pixels. A quad whose edge falls inside a pixel is blurred by the screen's own smoothing, and a figure of cells that is blurred is
//! no longer a figure of cells: a cell is `round(1.64 points x the device's scale)` pixels (2 pixels at 1x, 3 at 2x: 3.3 pixels of the video's recording, which
//! has 2.0189 to the point), and the figure's top left corner is a whole pixel too. So the creature is 32 by 20 points at 1x and 24 by 15 at 2x, never in
//! between; the video's is 26.3 by 16.4.
//!
//! THE SMEAR. A handle that is carried fast is drawn again behind itself, a copy each 1.3 cells of the way over the last `reach` cells, each faint (the video:
//! its eyes become a row of slits, its legs a comb and its arm one long bar), and as the handle slows the copies draw in and it is whole again. How far back
//! the smear goes is what the handle covers in one frame of the video's exposure (`SMEAR_SECONDS`, 13 ms), so a hand's drag makes it a few cells long (the
//! video's drag frames are 1.15 to 1.3 times as long as the figure) and only a flick makes it the longest, about 2.2 times as long as the figure.

use super::drag;
use crate::vendors::effort_look::Sprite;

/// How many points one cell of the video's creature is: its cell is 3.3 pixels of a recording that has 2.0189 pixels to the point.
pub const CELL_POINTS: f32 = 1.64;

/// A rectangle of cells: `col` and `row` of its top left cell, and how many `cols` wide and `rows` high it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub col: u8,
    pub row: u8,
    pub cols: u8,
    pub rows: u8,
}

/// The runs of cells that are set in one row of `cols` bits (the leftmost cell is the highest bit of the sixteen): `(first column, how many)` for each.
fn runs(bits: u16, cols: u8) -> Vec<(u8, u8)> {
    let mut found = Vec::new();
    let mut start = None;
    for col in 0..=cols.min(16) {
        let set = col < cols.min(16) && bits & (1 << (15 - col)) != 0;
        match (set, start) {
            (true, None) => start = Some(col),
            (false, Some(first)) => {
                found.push((first, col - first));
                start = None;
            }
            _ => {}
        }
    }
    found
}

/// The cells of `rows` as the fewest rectangles: a run that stands in the same columns as one of the row above makes that rectangle one row taller, so that
/// the creature's body is a handful of quads and not a hundred and sixty.
pub fn blocks(rows: &[u16], cols: u8) -> Vec<Block> {
    let mut all: Vec<Block> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for (row, &bits) in rows.iter().enumerate() {
        let mut now = Vec::new();
        for (col, len) in runs(bits, cols) {
            match open.iter().copied().find(|&at| all[at].col == col && all[at].cols == len) {
                Some(at) => {
                    all[at].rows += 1;
                    now.push(at);
                }
                None => {
                    all.push(Block { col, row: row as u8, cols: len, rows: 1 });
                    now.push(all.len() - 1);
                }
            }
        }
        open = now;
    }
    all
}

/// Where a figure's cells stand on the device's pixels: one cell is `cell` pixels, and the top left corner of the figure is at `left` and `top` pixels, whole
/// numbers all. `scale` is the device's pixels to a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cells {
    pub scale: f32,
    pub cell: f32,
    pub left: f32,
    pub top: f32,
}

/// How many device pixels a cell takes at `scale` pixels to a point, and `unit` times the size of the video's creature (1 for the handle, a half for a
/// critter that crawls): a whole number, and at least one.
pub fn cell_pixels(unit: f32, scale: f32) -> f32 {
    (CELL_POINTS * unit * scale).round().max(1.0)
}

/// The cells of `sprite` with the middle of the figure at `centre` (points) on a device of `scale` pixels to a point.
pub fn cells(sprite: &Sprite, unit: f32, scale: f32, centre: (f32, f32)) -> Cells {
    let cell = cell_pixels(unit, scale);
    let (across, high) = (f32::from(sprite.cols) * cell, sprite.body.len() as f32 * cell);
    Cells { scale, cell, left: (centre.0 * scale - across / 2.0).round(), top: (centre.1 * scale - high / 2.0).round() }
}

impl Cells {
    /// The rectangle of `block` as `(x, y, width, height)` in points: its edges are whole pixels, which the points give back as they were.
    pub fn rect(&self, block: Block) -> (f32, f32, f32, f32) {
        let at = |pixels: f32| pixels / self.scale;
        (
            at(self.left + f32::from(block.col) * self.cell),
            at(self.top + f32::from(block.row) * self.cell),
            at(f32::from(block.cols) * self.cell),
            at(f32::from(block.rows) * self.cell),
        )
    }

    /// The same figure `cells` cells further along the row (a whole number of pixels: a copy of the smear is as crisp as the figure).
    pub fn moved(&self, cells: f32) -> Cells {
        Cells { left: self.left + (cells * self.cell).round(), ..*self }
    }

    /// How wide and how high the figure is in points, for a sprite of `cols` by `rows` cells (what a test measures the drawn figure against).
    #[cfg(test)]
    pub fn size(&self, cols: u8, rows: usize) -> (f32, f32) {
        (f32::from(cols) * self.cell / self.scale, rows as f32 * self.cell / self.scale)
    }
}

/// How far apart the copies of a smear are, in cells, and how far behind the figure the last may be at the most: 19 cells, so that the figure and its smear
/// are at most 35 cells long, 2.2 times its own 16 (the video's longest).
pub const SMEAR_SPACING: f32 = 1.3;
pub const SMEAR_MOST: f32 = 19.0;
/// The time that the smear spans, in seconds: the video's creature is drawn again about 13 ms back, so the smear is as long as the handle goes in that time.
pub const SMEAR_SECONDS: f32 = 0.013;
/// How much of its light a copy keeps, nearest and farthest.
const SMEAR_NEAR: f32 = 0.30;
const SMEAR_FAR: f32 = 0.10;

/// One copy of the figure behind it: how many cells back it lies and how much of its light it keeps, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ghost {
    pub back: f32,
    pub alpha: f32,
}

/// The copies for a handle carried at `speed` points a second, the farthest first (the figure is drawn over them): none at a slow pace (under
/// `drag::TRAIL_FROM`), then as far back as the handle goes in `SMEAR_SECONDS` and no further than `SMEAR_MOST` cells, each fainter the further back it is
/// and all of them as firm as the pace is (`drag::trail_strength`: a handle that has just begun to move leaves a faint smear, not a hard one).
pub fn smear(speed: f32) -> Vec<Ghost> {
    let firmness = drag::trail_strength(speed);
    if firmness <= 0.0 {
        return Vec::new();
    }
    let reach = (speed.abs() * SMEAR_SECONDS / CELL_POINTS).min(SMEAR_MOST);
    let count = (reach / SMEAR_SPACING).floor() as usize;
    (1..=count)
        .rev()
        .map(|k| {
            let back = k as f32 * SMEAR_SPACING;
            Ghost { back, alpha: (SMEAR_NEAR + (SMEAR_FAR - SMEAR_NEAR) * (back / SMEAR_MOST).clamp(0.0, 1.0)) * firmness }
        })
        .collect()
}
