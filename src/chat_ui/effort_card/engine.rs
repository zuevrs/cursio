//! The show at the top stop of the track, as arithmetic: a kind, a seed and a time go in, the light of each cell of a small grid comes out. No
//! window and no clock are in this file, so that every number of it is pinned by a test, and the same seed at the same time is the same
//! picture on every machine (the glyph field's engine is the pattern: `chat_ui::glyph_field::engine`).
//!
//! The grid is four rows high and about as many columns as the track has room for (never more than `MOST_COLS`): a cell is a small square, its
//! light is 0 (off, a faint dot is still drawn) to 1 (hot), and the painter makes one canvas of them, never a view for each cell. Each of the
//! ten kinds of `vendors::effort_look::Show` is one agent's. Every kind is brighter towards the handle, which is at the right end of the
//! grid, so that the track reads as something that runs to it.
//!
//! Every kind is a CONTINUOUS function of the time: a head, a sprite or a wave stands BETWEEN the cells and gives each a share of its light by
//! how near it is, so that a picture drawn at any moment is as good as one drawn at a round number, and nothing steps at the pace of a timer
//! (the old engine drew a picture for each twelfth of a second and the window mixed two of them). A figure is built of three things: `spot`
//! (a soft round point of light), `sprite` (a little picture of cells that may stand between the cells) and a formula that is run for every
//! cell. Lights add the way light does (`Cells::add`: two halves make three quarters, a sum never passes the full).

use super::life;
use crate::vendors::effort_look::Show;
use std::f32::consts::{PI, TAU};

/// How many rows of cells the track has.
pub const ROWS: usize = 4;
/// The most columns of cells: a track is never wider than a card, and the count of cells is bounded by this and `ROWS`.
pub const MOST_COLS: usize = 48;
/// The fewest columns that make a picture of a show.
pub const LEAST_COLS: usize = 10;
/// The moment of the show, in seconds, that is drawn where it does not move (motion off, a script that does not step it): not the first, which
/// is a track with nothing on it yet.
pub const STILL_T: f32 = 2.0;

/// How many columns a track `width` points wide has when each cell takes `pitch` points.
pub fn columns_for(width: f32, pitch: f32) -> usize {
    ((width / pitch).floor() as usize).clamp(LEAST_COLS, MOST_COLS)
}

/// One picture of the show.
#[derive(Clone, Debug, PartialEq)]
pub struct Cells {
    pub cols: usize,
    /// The light of each cell, 0 to 1, column by column (`light[col * ROWS + row]`, row 0 at the top).
    pub light: Vec<f32>,
    /// How strongly the head at the handle glows in this picture, 0 to 1.
    pub head: f32,
}

impl Cells {
    /// The light of the cell at `col`, `row`.
    pub fn at(&self, col: usize, row: usize) -> f32 {
        self.light[col * ROWS + row]
    }

    pub(super) fn new(cols: usize) -> Cells {
        Cells { cols, light: vec![0.0; cols * ROWS], head: 0.0 }
    }

    /// Adds `v` (0 to 1) of light to a cell as light adds: the cell takes that share of what it still lacks of the full, so that two halves make
    /// three quarters and no sum passes 1. A cell off the grid is nobody's.
    pub(super) fn add(&mut self, col: i32, row: i32, v: f32) {
        if col >= 0 && (col as usize) < self.cols && row >= 0 && (row as usize) < ROWS && v > 0.0 {
            let cell = &mut self.light[col as usize * ROWS + row as usize];
            *cell += v.min(1.0) * (1.0 - *cell);
        }
    }

    /// A soft round point of light at `x`, `y` (in cells, the middle of the cell at column 0, row 0 being 0, 0): `peak` at its middle, falling off
    /// as a bell with `sx` across and `sy` down, so that it may stand anywhere between the cells and moves smoothly over them.
    fn spot(&mut self, x: f32, y: f32, sx: f32, sy: f32, peak: f32) {
        if peak <= 0.003 || x + 3.0 * sx < 0.0 || x - 3.0 * sx > self.cols as f32 - 1.0 {
            return;
        }
        let first = (x - 3.0 * sx).floor().max(0.0) as i32;
        let last = (x + 3.0 * sx).ceil().min(self.cols as f32 - 1.0) as i32;
        for col in first..=last {
            let across = gauss(col as f32 - x, sx);
            for row in 0..ROWS as i32 {
                self.add(col, row, peak * across * gauss(row as f32 - y, sy));
            }
        }
    }

    /// A little picture of cells with its top left corner at `x`, `y` (any place, so that it may stand between the cells: each of its cells
    /// gives its light to the four cells it touches by how much of them it covers, and the shares of one cell are summed before the cell takes
    /// them, so that a picture that slides keeps its light), `gain` of the light that the picture says.
    fn sprite<const W: usize, const H: usize>(&mut self, x: f32, y: f32, art: &[[f32; W]; H], gain: f32) {
        let (left, top) = (x.floor(), y.floor());
        let (fx, fy) = (x - left, y - top);
        let mut share = [[0.0_f32; 8]; 6];
        for (r, line) in art.iter().enumerate() {
            for (c, &v) in line.iter().enumerate() {
                if v <= 0.0 {
                    continue;
                }
                share[r][c] += v * (1.0 - fx) * (1.0 - fy);
                share[r][c + 1] += v * fx * (1.0 - fy);
                share[r + 1][c] += v * (1.0 - fx) * fy;
                share[r + 1][c + 1] += v * fx * fy;
            }
        }
        for (r, line) in share.iter().enumerate().take(H + 1) {
            for (c, &v) in line.iter().enumerate().take(W + 1) {
                self.add(left as i32 + c as i32, top as i32 + r as i32, v.min(1.0) * gain);
            }
        }
    }
}

/// A number from a seed and three words, evenly 0 to 1: the same words always give the same number.
pub(super) fn unit(seed: u64, a: u64, b: u64, c: u64) -> f32 {
    let mut x = seed ^ a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xC2B2_AE3D_27D4_EB4F).rotate_left(21) ^ c.wrapping_mul(0x1656_67B1_9E37_79F9).rotate_left(42);
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    x = x.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    x ^= x >> 33;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// How the show glows towards the handle: faint at the far end, full at the handle.
fn ramp(col: usize, cols: usize) -> f32 {
    (col as f32 + 1.0) / cols as f32
}

/// A bell: 1 at `d` = 0, falling to 0.6 at `sigma` and to 0.01 at three of them.
pub(super) fn gauss(d: f32, sigma: f32) -> f32 {
    (-(d * d) / (2.0 * sigma * sigma)).exp()
}

/// 0 up to `from`, 1 from `to` on, and an even curve between (no corner at either end).
fn smooth(x: f32, from: f32, to: f32) -> f32 {
    let u = ((x - from) / (to - from)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// A slow swell between 0 and 1 that takes `period` seconds.
fn breath(t: f32, period: f32) -> f32 {
    0.5 + 0.5 * (TAU * t / period).sin()
}

/// The faint light that every cell has even where nothing passes, a little more towards the handle, and the dust: about a fifth of the cells
/// wake and sleep slowly, each at a pace of its own, so that the track is never a dead grid between the figures.
fn ground(cells: &mut Cells, seed: u64, t: f32, dust: f32) {
    let cols = cells.cols;
    for col in 0..cols {
        let towards = ramp(col, cols);
        for row in 0..ROWS {
            let (c, r) = (col as u64, row as u64);
            let mut light = 0.04 + 0.12 * towards * towards;
            if unit(seed, 60, c, r) < 0.22 {
                let rate = 0.30 + 0.50 * unit(seed, 61, c, r);
                let wake = 0.5 + 0.5 * (TAU * (t * rate + unit(seed, 62, c, r))).sin();
                light += dust * wake.powi(3) * (0.5 + 0.5 * towards);
            }
            cells.add(col as i32, row as i32, light);
        }
    }
}

/// How much the dust of the ground takes part in a kind: a lot where the stars are the point, none where the figure is made of cells that must
/// not be taken for specks (the strokes, the bars, the scan).
fn dust_of(show: Show) -> f32 {
    match show {
        Show::Starfall => 0.26,
        Show::Comet | Show::Critters | Show::Orbit => 0.16,
        Show::Wave | Show::Glyphs | Show::Pulse | Show::Scan | Show::Bars | Show::Courier => 0.0,
    }
}

/// The picture of `show` at `t` seconds after it began, for a `seed` (the pane's, so that two panes do not play in step) over `cols` columns.
pub fn frame(show: Show, seed: u64, t: f32, cols: usize) -> Cells {
    let cols = cols.clamp(LEAST_COLS, MOST_COLS);
    let t = t.max(0.0);
    let mut cells = Cells::new(cols);
    ground(&mut cells, seed, t, dust_of(show));
    cells.head = 0.6 + 0.4 * breath(t, 1.6);
    match show {
        Show::Comet => comet(&mut cells, seed, t),
        Show::Critters => critters(&mut cells, seed, t),
        Show::Starfall => starfall(&mut cells, seed, t),
        Show::Wave => wave(&mut cells, t),
        Show::Orbit => orbit(&mut cells, seed, t),
        Show::Glyphs => glyphs(&mut cells, seed, t),
        Show::Pulse => pulse(&mut cells, t),
        Show::Scan => scan(&mut cells, t),
        Show::Bars => bars(&mut cells, seed, t),
        Show::Courier => courier(&mut cells, seed, t),
    }
    life::add(&mut cells, show, seed, t);
    for light in &mut cells.light {
        *light = light.clamp(0.0, 1.0);
    }
    cells.head = cells.head.clamp(0.0, 1.0);
    cells
}

/// Four comets fly to the handle, each a hot head with a tail that thins out behind it and follows the way the head went, and each lap on
/// another lane. The handle flares as one arrives.
fn comet(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    let span = cols as f32 + 30.0;
    let mut flare = 0.0_f32;
    for i in 0..4_u64 {
        let speed = 12.0 + 8.0 * unit(seed, 1, i, 0);
        let travelled = t * speed + unit(seed, 2, i, 0) * span;
        let lap = (travelled / span).floor() as u64;
        let head = travelled % span - 8.0;
        let lane = 0.2 + 2.6 * unit(seed, 3, i, lap);
        let phase = unit(seed, 4, i, lap) * TAU;
        flare = flare.max(gauss(head - (cols as f32 - 1.0), 1.8));
        for col in 0..cols {
            let behind = head - col as f32;
            // Ahead of the head the light is a short glow, behind it a tail that thins out.
            let along = if behind >= 0.0 { (-behind / 6.5).exp() } else { gauss(behind, 0.8) };
            if along < 0.01 {
                continue;
            }
            // The way wanders a little from row to row, and the tail lies on the way the head took.
            let y = lane + 0.55 * (col as f32 * 0.17 + phase).sin();
            let shine = 0.55 + 0.45 * ramp(col, cols);
            for row in 0..ROWS {
                cells.add(col as i32, row as i32, 1.3 * along * shine * gauss(row as f32 - y, 0.6));
            }
        }
    }
    cells.head = (0.45 + 0.2 * breath(t, 1.6) + 0.55 * flare).min(1.0);
}

/// The little creature of Claude Code, five cells wide and three high: a head, two eyes (the cells that are left dark), arms, and legs that take
/// turns (the two pictures of the legs are mixed by the step).
const CRITTER: [[[f32; 5]; 3]; 2] = [
    [[0.0, 1.0, 1.0, 1.0, 0.0], [0.8, 0.0, 1.0, 0.0, 0.8], [0.0, 0.7, 0.0, 0.7, 0.0]],
    [[0.0, 1.0, 1.0, 1.0, 0.0], [0.8, 0.0, 1.0, 0.0, 0.8], [0.7, 0.0, 0.7, 0.0, 0.7]],
];

/// Five little creatures walk to the handle, each at a pace that swells and falls, hopping as they step, with a ghost of themselves behind,
/// and the last of them goes into the handle.
fn critters(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    let span = cols as f32 + 10.0;
    let mut flare = 0.0_f32;
    for i in 0..5_u64 {
        let speed = 2.6 + 1.8 * unit(seed, 10, i, 0);
        let phase = unit(seed, 12, i, 0) * TAU;
        // The pace is the speed times (1 - 0.45 cos), never below half of it, and what has been walked is its sum.
        let walked = speed * (t - 0.45 * (1.3 * t + phase).sin() / 1.3);
        let at = ((i as f32 + 0.6 * unit(seed, 11, i, 0)) * span / 5.0 + walked) % span - 5.0;
        let step = walked * 1.15 + i as f32 * 0.37;
        // The legs change over a little more than a third of a stride (the sine from -0.55 to 0.55), so that a cell at the handle, where the creature is at
        // its full light, never steps by more than the engine's pin allows (0.12 in a 240th of a second; it was 0.1209 with the full light there).
        let legs = smooth((TAU * step).sin(), -0.55, 0.55);
        let hop = 0.35 * (TAU * step).sin().abs();
        // Two lanes, the creature standing on rows 0 to 2 or on rows 1 to 3 (a little under the row line, so that its hop never leaves the grid).
        let row = if i % 2 == 0 { 0.35 } else { 0.65 };
        let middle = at + 2.0;
        // The light of a creature falls off a good deal to the left: the video's near third of the track is 1.66 times the far third in luminance over a
        // ground of 27, so over the ground the light of a creature is about three times as strong near the handle as at the far end (`build73_effort_signatures`, t3).
        // It is at the full from nine tenths of the track on, where the creature is still whole, and not only at the handle where it is already fading.
        let shine = 0.22 + 0.78 * (1.12 * ramp(middle.round().clamp(0.0, cols as f32 - 1.0) as usize, cols)).min(1.0);
        // Near the handle the creature fades into it.
        let into = 1.0 - smooth(middle, cols as f32 - 6.0, cols as f32 - 1.0);
        flare = flare.max(smooth(middle, cols as f32 - 8.0, cols as f32 - 4.0) * into);
        let art: [[f32; 5]; 3] = std::array::from_fn(|r| std::array::from_fn(|c| CRITTER[0][r][c] * (1.0 - legs) + CRITTER[1][r][c] * legs));
        for (ghost, weight) in [(2.0, 0.07), (1.0, 0.17)] {
            cells.sprite(at - 1.2 * ghost, row - hop, &art, weight * shine * into);
        }
        cells.sprite(at, row - hop, &art, shine * into);
    }
    cells.head = (0.5 + 0.2 * breath(t, 2.4) + 0.5 * flare).min(1.0);
}

/// How many shooting stars Starfall has in the air at most: the video shows two or three at a time, each in its own row.
const STREAKS: u64 = 3;
/// How a streak's tail falls away behind its head, as the video's cells measured it: a quick part that is half as bright four cells behind the head
/// and a thin one that goes on for twenty (`tail`, in cells: the share and the length of each).
const TAIL_QUICK: (f32, f32) = (0.55, 3.5);
const TAIL_THIN: (f32, f32) = (0.45, 15.0);
/// How fast a head flies to the left, in cells a second, from the least to the most as (least, spread): the video's is 30 (three cells in a tenth of a
/// second; two and four are the next most). The most is also what the soft front of a head is slow enough for (no cell may change by more than 0.12 in a 240th).
const STREAK_SPEED: (f32, f32) = (24.0, 12.0);

/// The light of a streak's tail `behind` cells to the right of the head (1 at the head), and the soft front of the head to its left.
fn streak_light(behind: f32) -> f32 {
    if behind >= 0.0 {
        TAIL_QUICK.0 * (-behind / TAIL_QUICK.1).exp() + TAIL_THIN.0 * (-behind / TAIL_THIN.1).exp()
    } else {
        gauss(behind, 0.9)
    }
}

/// Shooting stars fly to the left from the handle's end of the track, as the post's Starfall does: each a white head with a long tail to the right of
/// it (two cells are at the full light, then it thins out), one to a row, two or three at once, and four-point sparkles open and close on the cells.
fn starfall(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    for i in 0..STREAKS {
        let period = 0.85 + 0.5 * unit(seed, 20, i, 0);
        let cycles = t / period + unit(seed, 21, i, 0);
        let (lap, age) = (cycles.floor() as u64, cycles.fract());
        let speed = STREAK_SPEED.0 + STREAK_SPEED.1 * unit(seed, 22, i, lap);
        let row = ((unit(seed, 23, i, lap) * ROWS as f32).floor() as i32).clamp(0, ROWS as i32 - 1);
        // Born in the right three fifths of the track and gone before it reaches the far end, or soon after.
        let born = (0.4 + 0.6 * unit(seed, 24, i, lap)) * (cols as f32 - 2.0);
        let head = born - speed * age * period;
        let shown = smooth(age, 0.0, 0.08) * (1.0 - smooth(age, 0.6, 1.0));
        for col in 0..cols {
            cells.add(col as i32, row, shown * streak_light(col as f32 - head));
        }
    }
    for j in 0..4_u64 {
        let cycle = 3.2 + 1.6 * unit(seed, 25, j, 0);
        let cycles = t / cycle + unit(seed, 26, j, 0);
        let (lap, age) = (cycles.floor() as u64, cycles.fract());
        let col = (1.0 + unit(seed, 27, j, lap) * (cols as f32 - 9.0)).floor() as i32;
        let row = (unit(seed, 28, j, lap) * ROWS as f32).floor() as i32;
        let glint = (PI * age).sin().powi(10);
        cells.add(col, row, glint);
        for (across, down, share) in [(-1, 0, 0.6), (1, 0, 0.6), (-2, 0, 0.28), (2, 0, 0.28), (0, -1, 0.45), (0, 1, 0.45)] {
            cells.add(col + across, row + down, share * glint);
        }
    }
}

/// Two ribbons of light swell and roll over the track, as a cloud's edge does, each brightest where its crest runs.
fn wave(cells: &mut Cells, t: f32) {
    let cols = cells.cols;
    for ribbon in 0..2 {
        let k = ribbon as f32;
        for col in 0..cols {
            let x = col as f32;
            let middle = 1.5 + 1.15 * (0.30 * x - 2.0 * t + 2.1 * k).sin() + 0.35 * (0.13 * x + 0.7 * t + k).sin();
            let crest = 0.16 + 0.84 * (0.5 + 0.5 * (0.21 * x - 1.2 * t + 3.1 * k).sin()).powi(2);
            let shine = 0.35 + 0.65 * ramp(col, cols);
            for row in 0..ROWS {
                cells.add(col as i32, row as i32, 1.1 * crest * shine * gauss(row as f32 - middle, 0.55 + 0.1 * k));
            }
        }
    }
}

/// Eleven specks stream to the handle, slowly at first and faster as they come near (each with a tail as long as it is quick, and drawn in
/// towards the middle row), and two small lights go round the handle with a trail.
fn orbit(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    for i in 0..11_u64 {
        let speed = 0.24 + 0.18 * unit(seed, 30, i, 0);
        let travelled = t * speed + unit(seed, 31, i, 0);
        let lap = travelled.floor() as u64;
        let u = travelled.fract();
        let x = (cols as f32 + 1.0) * u.powf(1.8) - 1.0;
        let pace = (cols as f32 + 1.0) * 1.8 * u.powf(0.8) * speed;
        let tail = 0.5 + 0.12 * pace;
        let lane = 0.2 + 2.6 * unit(seed, 32, i, lap);
        let y = lane + (1.5 - lane) * u.powi(3);
        // A speck is born and goes into the handle without a jump: it fades in over the first of its way and out over the last.
        let alive = smooth(u, 0.0, 0.06) * (1.0 - smooth(u, 0.9, 0.99));
        for col in 0..cols {
            let behind = x - col as f32;
            let along = if behind >= 0.0 { (-behind / tail).exp() } else { gauss(behind, 0.6) };
            if along < 0.01 {
                continue;
            }
            for row in 0..ROWS {
                cells.add(col as i32, row as i32, alive * (0.4 + 0.6 * u) * along * gauss(row as f32 - y, 0.55));
            }
        }
    }
    let (cx, cy) = (cols as f32 - 3.2, 1.5);
    for light in 0..2 {
        let angle = TAU * (t / 2.6 + light as f32 * 0.5);
        for trail in 0..8 {
            let a = angle - 0.2 * trail as f32;
            cells.spot(cx + 5.6 * a.cos(), cy + 1.9 * a.sin(), 0.62, 0.62, (-0.45 * trail as f32).exp());
        }
    }
}

/// The little strokes that the `Glyphs` show carries, three rows of three cells (a bit is a lit cell, the left one highest).
const STROKES: [[u8; 3]; 6] = [
    [0b100, 0b010, 0b100], // >
    [0b000, 0b000, 0b111], // _
    [0b111, 0b101, 0b101], // pi
    [0b010, 0b111, 0b010], // +
    [0b001, 0b010, 0b100], // /
    [0b111, 0b000, 0b111], // =
];

/// Small strokes run to the handle as a ticker does, each waiting a moment and then sliding on by a cell, the front of each brighter than its
/// tail: a chevron, an underscore, a pi, a plus, a slash, an equals sign, each three cells wide.
fn glyphs(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    let span = cols as f32 + 4.0;
    for slot in 0..7_u64 {
        let moved = t * 4.2 + slot as f32 * 6.0;
        let (whole, part) = (moved.floor(), moved.fract());
        let travelled = whole + smooth(part, 0.5, 1.0);
        let lap = (travelled / span).floor() as u64;
        let x = travelled % span - 3.0;
        let stroke = &STROKES[(unit(seed, 40, slot, lap) * STROKES.len() as f32) as usize % STROKES.len()];
        let lane = (unit(seed, 41, slot, lap) * 2.0).floor();
        let art: [[f32; 3]; 3] = std::array::from_fn(|row| std::array::from_fn(|part| if stroke[row] & (0b100 >> part) != 0 { [0.55, 0.78, 1.0][part] } else { 0.0 }));
        let shine = 0.6 + 0.4 * ramp((x + 1.0).round().clamp(0.0, cols as f32 - 1.0) as usize, cols);
        cells.sprite(x, lane, &art, shine);
    }
}

/// Rings of light leave the handle, one a second, and spread over the track as they fade.
fn pulse(cells: &mut Cells, t: f32) {
    let cols = cells.cols;
    let handle = cols as f32 - 1.8;
    let beat = t % 0.9;
    for ring in 0..4 {
        let age = (t + ring as f32 * 0.9) % 3.6;
        let reach = age * 12.0;
        let strength = 1.2 * (-age / 1.5).exp() * smooth(age, 0.0, 0.12);
        for col in 0..cols {
            for row in 0..ROWS {
                let d = ((handle - col as f32).powi(2) + (1.25 * (row as f32 - 1.5)).powi(2)).sqrt();
                cells.add(col as i32, row as i32, strength * gauss(d - reach, 0.85));
            }
        }
    }
    for col in 0..cols {
        for row in 0..ROWS {
            let d = ((handle - col as f32).powi(2) + (1.25 * (row as f32 - 1.5)).powi(2)).sqrt();
            cells.add(col as i32, row as i32, 0.35 * (-d / 4.0).exp());
        }
    }
    cells.head = 0.55 + 0.45 * smooth(beat, 0.0, 0.06) * (-(beat - 0.06).max(0.0) * 3.8).exp();
}

/// A bright bar sweeps the track to and fro, slowing at each end, with a glow behind it and a faint one ahead, as a cursor leaves: the glow
/// goes from one side to the other with the bar's pace (at the turn it is the same on both sides), so that nothing jumps when it turns.
fn scan(cells: &mut Cells, t: f32) {
    let cols = cells.cols;
    let period = 5.2;
    // The sweep begins at the left end a little after the show does, so that the still moment (`STILL_T`) finds the bar in the middle of the track.
    let phase = TAU * (t - 0.65) / period;
    let place = 0.5 - 0.5 * phase.cos();
    // How much of the way the bar goes to the right (1) or to the left (0) right now.
    let to_right = 0.5 + 0.5 * phase.sin();
    let at = 1.0 + place * (cols as f32 - 6.0);
    for col in 0..cols {
        let d = col as f32 - at;
        let trailing = if d < 0.0 { to_right } else { 1.0 - to_right };
        let wake = (0.18 + 0.60 * trailing) * (-d.abs() / (2.0 + 3.5 * trailing)).exp();
        let bar = gauss(d, 0.62);
        for (row, gain) in [0.85, 1.0, 1.0, 0.85].into_iter().enumerate() {
            cells.add(col as i32, row as i32, bar.max(wake) * gain);
        }
    }
    cells.head = 0.5 + 0.5 * place;
}

/// Columns rise and fall, each at a pace of its own and taller towards the handle, with a hot top cell and a peak that hangs above a bar as
/// it falls.
fn bars(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    for col in 0..cols {
        let c = col as u64;
        let (a, b) = (1.3 + 2.4 * unit(seed, 50, c, 0), 0.6 + 1.2 * unit(seed, 51, c, 0));
        let tall = |at: f32| {
            let swing = 0.62 * (0.5 + 0.5 * (a * at + 1.7 * col as f32).sin()) + 0.38 * (0.5 + 0.5 * (b * at + 0.9 * col as f32 + 2.0).sin());
            (0.10 + 0.90 * swing) * (0.42 + 0.58 * ramp(col, cols))
        };
        let height = tall(t);
        let peak = height.max(tall(t - 0.15)).max(tall(t - 0.30));
        for row in 0..ROWS {
            // The body of a bar is a calm light, the cell at its top is hot, and the cell that is only part full is part lit.
            let level = height * ROWS as f32 - (ROWS - 1 - row) as f32;
            let lit = level.clamp(0.0, 1.0);
            let body = 0.30 + 0.62 * (1.0 - (level - 1.0).clamp(0.0, 1.0)).powi(2);
            cells.add(col as i32, row as i32, lit * body);
        }
        let hang = (ROWS - 1) as f32 - peak * ROWS as f32 + 0.5;
        for row in 0..ROWS {
            cells.add(col as i32, row as i32, 0.9 * gauss(row as f32 - hang, 0.45));
        }
    }
}

/// How fast a courier crosses the track, in cells a second: a comet does 12 to 20, so this reads as a streak that is there and gone and not as a dot that creeps.
const COURIER_SPEED: f32 = 32.0;
/// How far its light reaches ahead of it (a short glow, in cells) and how long the line behind it is (the cells in which that thins out to a third).
const COURIER_FRONT: f32 = 1.3;
const COURIER_TRAIL: f32 = 8.0;
/// How long it rests after it has delivered, in seconds, before the next errand: the letter shows and fades in this time.
const COURIER_REST: f32 = 1.5;
/// The letter that it leaves at the handle: four cells wide and three high, a flap that is a little dimmer in the middle.
const COURIER_LETTER: [[f32; 4]; 3] = [[0.8, 1.0, 1.0, 0.8], [1.0, 0.55, 0.55, 1.0], [1.0, 1.0, 1.0, 1.0]];

/// Two messengers run along the track in turns, each in a lane of its own for each errand: a hot head with a thin line of light that streams behind it, fast and straight. At the handle it stops, the line
/// settles and a small letter stands there for a moment and fades, and the handle flares as it lands. Then the next errand begins in another lane. The second runs half an errand behind the first, so that
/// the track always has a messenger on its way or a letter to see.
fn courier(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    // Where the messenger stops, in cells from the left: just before the letter, which lies from `cols - 5` on (its four cells end inside the grid).
    let door = cols as f32 - 6.0;
    let mut flare = 0.0_f32;
    for i in 0..2_u64 {
        let speed = COURIER_SPEED * (0.92 + 0.16 * unit(seed, 90, i, 0));
        // Seconds on the way (from a little before the left end to the door) and in all, with the rest.
        let flight = (door + 6.0) / speed;
        let cycle = flight + COURIER_REST;
        let cycles = t / cycle + 0.5 * i as f32 + 0.25 * unit(seed, 91, i, 0);
        let lap = cycles.floor() as u64;
        let age = cycles.fract() * cycle;
        // The two lanes that a letter of three rows can lie in, taken by lot for each errand; the line runs in the middle row of it.
        let top = (unit(seed, 92, i, lap) * 2.0).floor();
        let lane = top as i32 + 1;
        // Seconds since it came to the door: negative on the way.
        let since = age - flight;
        let head = (age * speed - 6.0).min(door);
        // The line calms down once it has arrived, and is gone when the letter is.
        let settle = 1.0 - 0.65 * smooth(since, 0.0, 0.4) - 0.35 * smooth(since, 0.4, COURIER_REST);
        flare = flare.max(smooth(since, 0.0, 0.12) * (1.0 - smooth(since, 0.12, 0.6)));
        for col in 0..cols {
            let behind = head - col as f32;
            // Ahead of the head the light is a short glow, behind it a line that thins out.
            let along = if behind >= 0.0 { (-behind / COURIER_TRAIL).exp() } else { gauss(behind, COURIER_FRONT) };
            if along < 0.01 {
                continue;
            }
            let shine = 0.5 + 0.5 * ramp(col, cols);
            for (side, share) in [(0, 1.0), (-1, 0.2), (1, 0.2)] {
                cells.add(col as i32, lane + side, 1.25 * along * settle * shine * share);
            }
        }
        let letter = smooth(since, 0.0, 0.25) * (1.0 - smooth(since, 0.7, COURIER_REST));
        cells.sprite(cols as f32 - 5.0, top, &COURIER_LETTER, 0.95 * letter);
    }
    cells.head = (0.45 + 0.2 * breath(t, 1.6) + 0.55 * flare).min(1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_add_as_light_does_two_halves_make_three_quarters_and_no_sum_passes_the_full() {
        let mut cells = Cells::new(10);
        cells.add(2, 1, 0.5);
        assert_eq!(cells.at(2, 1), 0.5);
        cells.add(2, 1, 0.5);
        assert_eq!(cells.at(2, 1), 0.75);
        cells.add(2, 1, 1.0);
        assert_eq!(cells.at(2, 1), 1.0);
        cells.add(2, 1, 7.0);
        assert_eq!(cells.at(2, 1), 1.0, "more than the full is the full");
        for (col, row) in [(-1, 0), (10, 0), (0, -1), (0, ROWS as i32), (400, 400)] {
            let before = cells.clone();
            cells.add(col, row, 1.0);
            assert_eq!(cells, before, "a cell off the grid is nobody's: {col}, {row}");
        }
    }

    #[test]
    fn a_sprite_that_slides_between_the_cells_keeps_all_of_its_light() {
        let art = [[1.0_f32; 5]; 3];
        for step in 0..=10 {
            for lift in 0..=4 {
                let mut cells = Cells::new(30);
                cells.sprite(10.0 + step as f32 / 10.0, lift as f32 / 4.0, &art, 1.0);
                let total: f32 = cells.light.iter().sum();
                assert!((total - 15.0).abs() < 1e-3, "at {step}/10 across and {lift}/4 down the sprite has {total} of 15");
            }
        }
        let mut cells = Cells::new(30);
        cells.sprite(10.0, 1.0, &art, 0.5);
        assert!((cells.at(12, 2) - 0.5).abs() < 1e-6, "a whole-cell place gives the cell the gain");
        assert_eq!(cells.at(9, 2), 0.0);
        assert_eq!(cells.at(15, 2), 0.0);
    }

    #[test]
    fn a_spot_is_a_bell_that_may_stand_between_cells_and_is_the_same_on_both_sides() {
        let mut cells = Cells::new(20);
        cells.spot(8.0, 1.0, 0.6, 0.6, 0.8);
        assert!((cells.at(8, 1) - 0.8).abs() < 1e-6, "its peak is on the cell it stands on");
        assert!((cells.at(7, 1) - cells.at(9, 1)).abs() < 1e-6, "and it is the same to the left and to the right");
        assert!(cells.at(7, 1) < 0.2 && cells.at(6, 1) < 0.01, "and falls away fast");
        let mut between = Cells::new(20);
        between.spot(8.5, 1.0, 0.6, 0.6, 0.8);
        assert!((between.at(8, 1) - between.at(9, 1)).abs() < 1e-6, "between two cells it gives them the same");
        assert!(between.at(8, 1) < 0.8);
        let mut far = Cells::new(20);
        far.spot(-9.0, 1.0, 0.6, 0.6, 1.0);
        far.spot(40.0, 1.0, 0.6, 0.6, 1.0);
        assert!(far.light.iter().all(|&light| light == 0.0), "a spot that is off the grid lights nothing");
    }

    #[test]
    fn the_columns_follow_the_width_between_the_least_and_the_most() {
        assert_eq!(columns_for(264.0, 6.0), 44);
        assert_eq!(columns_for(10.0, 6.0), LEAST_COLS);
        assert_eq!(columns_for(5000.0, 6.0), MOST_COLS);
    }

    #[test]
    fn the_curves_have_no_corner_at_their_ends_and_the_numbers_are_even() {
        assert_eq!(smooth(-1.0, 0.0, 1.0), 0.0);
        assert_eq!(smooth(2.0, 0.0, 1.0), 1.0);
        assert!((smooth(0.5, 0.0, 1.0) - 0.5).abs() < 1e-6);
        assert!(smooth(0.001, 0.0, 1.0) < 1e-4, "it leaves 0 flat");
        assert!(smooth(0.999, 0.0, 1.0) > 1.0 - 1e-4, "and arrives at 1 flat");
        assert_eq!(gauss(0.0, 0.7), 1.0);
        assert!((gauss(0.7, 0.7) - 0.6065).abs() < 1e-3);
        let mean = (0..4_000_u64).map(|k| unit(7, k, k / 3, 1)).sum::<f32>() / 4_000.0;
        assert!((mean - 0.5).abs() < 0.03, "the numbers are spread evenly: {mean}");
        assert_eq!(unit(1, 2, 3, 4), unit(1, 2, 3, 4));
        assert_ne!(unit(1, 2, 3, 4), unit(1, 2, 3, 5));
    }
}
