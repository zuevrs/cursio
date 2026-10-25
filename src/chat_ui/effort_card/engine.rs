//! The show at the top stop of the track, as arithmetic: a kind, a seed and a time go in, the light of each cell of a small grid comes out. No
//! window and no clock are in this file, so that every number of it is pinned by a test, and the same seed at the same time is the same
//! picture on every machine (the mascot's engine is the pattern: `chat_ui::mascot::engine`).
//!
//! The grid is three rows high and about as many columns as the track has room for (never more than `MOST_COLS`): a cell is a small square,
//! its light is 0 (off, a faint dot is still drawn) to 1 (the lit colour of the look), and the painter makes one canvas of them, never a view
//! for each cell. Each of the nine kinds of `vendors::effort_look::Show` is one agent's. Every kind is brighter towards the handle, which is
//! at the right end of the grid, so that the track reads as something that runs to it.
//!
//! A kind is drawn as a picture for each TICK (`TICKS_A_SECOND` of them in a second), and what the window is given at a moment in between
//! is the mix of the two pictures it falls between (`frame_at`), so that a cell fades from one light to the next and a head that moves a
//! cell in a tick glides over it, whatever the pace of the frames that the display asks for.

use crate::vendors::effort_look::Show;

/// How many rows of cells the track has.
pub const ROWS: usize = 3;
/// The most columns of cells: a track is never wider than a card, and the count of cells is bounded by this and `ROWS`.
pub const MOST_COLS: usize = 48;
/// The fewest columns that make a picture of a show.
pub const LEAST_COLS: usize = 10;
/// How many pictures of each kind there are in a second. The window shows a frame at each refresh of the display, and what lies between two
/// of these pictures is their mix, so this is the pace of the figures and no longer the pace of the frames.
pub const TICKS_A_SECOND: u32 = 12;
/// The moment of the show, in seconds, that is drawn where it does not move (motion off, a script that does not step it): the moment of each
/// kind that reads best as a picture, not the first, which is a track nearly dark. It is a whole tick, so that it is a picture of one tick.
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

    fn new(cols: usize) -> Cells {
        Cells { cols, light: vec![0.0; cols * ROWS], head: 0.0 }
    }

    /// Lights a cell to at least `to` (a cell off the grid is nobody's).
    fn lift(&mut self, col: i32, row: usize, to: f32) {
        if col >= 0 && (col as usize) < self.cols && row < ROWS {
            let cell = &mut self.light[col as usize * ROWS + row];
            *cell = cell.max(to.clamp(0.0, 1.0));
        }
    }
}

/// A number from a seed and three words, evenly 0 to 1: the same words always give the same number.
fn unit(seed: u64, a: u64, b: u64, c: u64) -> f32 {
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

/// The faint light that every cell has even where nothing passes, a little more towards the handle.
fn ground(col: usize, cols: usize) -> f32 {
    0.10 + 0.22 * ramp(col, cols).powi(2)
}

/// The pictures of the little strokes that the `Glyphs` show carries, three rows of three cells (a bit is a lit cell, the left one highest).
const STROKES: [[u8; ROWS]; 6] = [
    [0b100, 0b010, 0b100], // >
    [0b000, 0b000, 0b111], // _
    [0b111, 0b101, 0b101], // pi
    [0b010, 0b111, 0b010], // +
    [0b001, 0b010, 0b100], // /
    [0b111, 0b000, 0b111], // =
];

/// The picture of `show` at `tick` (a twelfth of a second each) for a `seed` (the pane's, so that two panes do not play in step) over `cols`
/// columns.
pub fn frame(show: Show, seed: u64, tick: u32, cols: usize) -> Cells {
    let cols = cols.clamp(LEAST_COLS, MOST_COLS);
    let t = tick as f32 / TICKS_A_SECOND as f32;
    let mut cells = Cells::new(cols);
    for col in 0..cols {
        for row in 0..ROWS {
            cells.lift(col as i32, row, ground(col, cols));
        }
    }
    cells.head = 0.55 + 0.45 * (0.5 + 0.5 * (t * std::f32::consts::TAU / 1.6).sin());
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
    }
    cells
}

/// The picture of `show` at `t` seconds after it began: the pictures of the two ticks that `t` falls between, mixed by how far through the
/// tick it is. The light of every cell is then a continuous function of the time, and the most it changes in a fraction of a second is that
/// fraction of the change between two ticks (a cell goes from off to the full in no less than a tick).
pub fn frame_at(show: Show, seed: u64, t: f32, cols: usize) -> Cells {
    let ticks = t.max(0.0) * TICKS_A_SECOND as f32;
    let (tick, through) = (ticks.floor() as u32, ticks.fract());
    let from = frame(show, seed, tick, cols);
    if through <= 0.0 {
        return from;
    }
    let to = frame(show, seed, tick.saturating_add(1), cols);
    let light = from.light.iter().zip(&to.light).map(|(a, b)| a + (b - a) * through).collect();
    Cells { cols: from.cols, light, head: from.head + (to.head - from.head) * through }
}

/// A bright head runs along each row to the handle and leaves a trail that fades behind it.
fn comet(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    for row in 0..ROWS {
        let speed = 9.0 + 3.0 * row as f32;
        let period = (cols as f32 + 14.0) / speed;
        let head = ((t + unit(seed, 1, row as u64, 0) * period) % period) * speed - 6.0;
        for col in 0..cols {
            let behind = head - col as f32;
            if behind >= 0.0 {
                cells.lift(col as i32, row, (-behind / 7.0).exp() * (0.55 + 0.45 * ramp(col, cols)));
            }
        }
    }
}

/// Four little creatures crawl towards the handle: a body three cells long on one row and legs under it that take turns.
fn critters(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    let span = cols as f32 + 6.0;
    for i in 0..4_u64 {
        let speed = 2.4 + 2.2 * unit(seed, 10, i, 0);
        let at = (unit(seed, 11, i, 0) * span + t * speed) % span - 3.0;
        let body = at.floor() as i32;
        let row = (i % 2) as usize;
        let lit = 0.55 + 0.45 * ramp(body.clamp(0, cols as i32 - 1) as usize, cols);
        for part in 0..3 {
            cells.lift(body + part, row, lit * if part == 2 { 1.0 } else { 0.8 });
        }
        // The legs: two at the ends of the body, then one in the middle, as the creature steps.
        if ((t * 6.0 + i as f32).floor() as i32) & 1 == 0 {
            cells.lift(body, row + 1, lit * 0.7);
            cells.lift(body + 2, row + 1, lit * 0.7);
        } else {
            cells.lift(body + 1, row + 1, lit * 0.7);
        }
    }
}

/// Cells light up and fade like stars, one in about two, and a four-point sparkle stands at the handle.
fn starfall(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    for col in 0..cols {
        for row in 0..ROWS {
            let (c, r) = (col as u64, row as u64);
            if unit(seed, 20, c, r) <= 0.5 {
                continue;
            }
            let period = 1.4 + 2.4 * unit(seed, 21, c, r);
            let x = ((t - 0.12 * row as f32) / period + unit(seed, 22, c, r)).rem_euclid(1.0);
            cells.lift(col as i32, row, (1.0 - x).powi(3) * (0.6 + 0.4 * ramp(col, cols)));
        }
    }
    let pulse = 0.65 + 0.35 * (t * 5.0).sin();
    let last = cols as i32 - 1;
    cells.lift(last, 1, 1.0);
    cells.lift(last - 1, 1, 0.75 * pulse);
    cells.lift(last - 2, 1, 0.45 * pulse);
    cells.lift(last, 0, 0.6 * pulse);
    cells.lift(last, 2, 0.6 * pulse);
}

/// Slow waves of light swell towards the handle.
fn wave(cells: &mut Cells, t: f32) {
    let cols = cells.cols;
    for col in 0..cols {
        for row in 0..ROWS {
            let swell = (0.5 + 0.5 * (0.45 * col as f32 - 2.4 * t + 1.2 * row as f32).sin()).powi(2);
            cells.lift(col as i32, row, swell * (0.25 + 0.75 * ramp(col, cols)));
        }
    }
}

/// Fourteen cells stream into the handle, slowly at first and faster as they come near, and the cells round the handle ring.
fn orbit(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    for i in 0..14_u64 {
        let row = (i % ROWS as u64) as usize;
        let speed = 0.30 + 0.25 * unit(seed, 30, i, 0);
        let u = (t * speed + unit(seed, 31, i, 0)).rem_euclid(1.0);
        let col = ((cols - 1) as f32 * u.powf(1.7)).round() as i32;
        let lit = 0.45 + 0.55 * u;
        cells.lift(col, row, lit);
        cells.lift(col - 1, row, lit * 0.5);
    }
    for col in cols.saturating_sub(2)..cols {
        for row in 0..ROWS {
            cells.lift(col as i32, row, 0.45 + 0.45 * (0.5 + 0.5 * (t * 5.0 + row as f32).sin()));
        }
    }
}

/// Small strokes run to the handle: a chevron, an underscore, a pi, a plus, a slash, an equals sign, each three cells wide.
fn glyphs(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    let span = cols as f32 + 3.0;
    for slot in 0..7_u64 {
        let travelled = t * 4.5 + slot as f32 * 6.0;
        let lap = (travelled / span).floor() as u64;
        let x = travelled % span - 3.0;
        let stroke = &STROKES[(unit(seed, 40, slot, lap) * STROKES.len() as f32) as usize % STROKES.len()];
        let left = x.floor() as i32;
        for (row, bits) in stroke.iter().enumerate() {
            for part in 0..3 {
                if bits & (0b100 >> part) != 0 {
                    let col = left + part;
                    cells.lift(col, row, 0.55 + 0.45 * ramp(col.clamp(0, cols as i32 - 1) as usize, cols));
                }
            }
        }
    }
}

/// Rings of light spread from the handle and fade with the distance.
fn pulse(cells: &mut Cells, t: f32) {
    let cols = cells.cols;
    let handle = cols as f32 - 1.0;
    for col in 0..cols {
        for row in 0..ROWS {
            let d = (handle - col as f32) + 0.7 * (row as f32 - 1.0).abs();
            let ring = (0.5 + 0.5 * (d * 0.55 - t * 5.0).sin()).powi(3);
            cells.lift(col as i32, row, ring * (-d / 16.0).exp() * 1.15);
        }
    }
}

/// A block two cells wide sweeps the track to and fro and leaves a wake behind it, as a cursor does.
fn scan(cells: &mut Cells, t: f32) {
    let cols = cells.cols;
    let phase = (t * 0.45) % 2.0;
    let (place, right) = if phase < 1.0 { (phase, true) } else { (2.0 - phase, false) };
    let at = place * (cols as f32 - 1.0);
    for col in 0..cols {
        let d = col as f32 - at;
        let behind = if right { -d } else { d };
        let lit = if d.abs() < 1.0 {
            1.0
        } else if behind > 0.0 {
            0.8 * (-(behind - 1.0) / 5.0).exp()
        } else {
            0.0
        };
        for row in 0..ROWS {
            cells.lift(col as i32, row, lit);
        }
    }
}

/// Columns rise and fall, each at a pace of its own, taller towards the handle.
fn bars(cells: &mut Cells, seed: u64, t: f32) {
    let cols = cells.cols;
    for col in 0..cols {
        let rate = 1.6 + 2.6 * unit(seed, 50, col as u64, 0);
        let swing = 0.5 + 0.5 * (t * rate + col as f32 * 1.7).sin();
        let tall = swing * (0.35 + 0.65 * ramp(col, cols));
        let lit_rows = (tall * ROWS as f32 + 0.35).floor() as usize;
        for row in 0..ROWS {
            let from_bottom = ROWS - row;
            if from_bottom <= lit_rows {
                cells.lift(col as i32, row, if from_bottom == lit_rows { 1.0 } else { 0.6 });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLS: usize = 33;

    #[test]
    fn a_seed_and_a_tick_give_the_same_picture_every_time_for_every_kind() {
        for show in Show::ALL {
            for seed in [1_u64, 3, 41, 9_000] {
                for tick in [0_u32, 1, 7, 30, 240, 100_000] {
                    assert_eq!(frame(show, seed, tick, COLS), frame(show, seed, tick, COLS), "{show:?} seed {seed} tick {tick}");
                }
            }
        }
    }

    #[test]
    fn the_cells_are_bounded_whatever_the_width_and_every_light_is_between_off_and_full() {
        for show in Show::ALL {
            for cols in [0_usize, 1, 9, 10, 33, 48, 49, 400] {
                for tick in [0_u32, 5, 77, 1_000] {
                    let picture = frame(show, 7, tick, cols);
                    assert!((LEAST_COLS..=MOST_COLS).contains(&picture.cols), "{show:?} asked {cols} columns and drew {}", picture.cols);
                    assert_eq!(picture.light.len(), picture.cols * ROWS, "{show:?}: a cell for each place and no more");
                    assert!(picture.light.len() <= MOST_COLS * ROWS, "the count of cells is bounded: {}", picture.light.len());
                    assert!(picture.light.iter().all(|light| (0.0..=1.0).contains(light)), "{show:?} tick {tick}: a light out of 0 to 1");
                    assert!((0.0..=1.0).contains(&picture.head), "{show:?}: the head's glow is out of 0 to 1: {}", picture.head);
                }
            }
        }
    }

    #[test]
    fn every_kind_moves_with_the_time_and_lights_a_cell_nearly_to_the_full_within_six_seconds() {
        for show in Show::ALL {
            let first = frame(show, 5, 0, COLS);
            let moved = (1..=TICKS_A_SECOND * 4).any(|tick| frame(show, 5, tick, COLS) != first);
            assert!(moved, "{show:?} stands still for four seconds");
            let peak = (0..TICKS_A_SECOND * 6).flat_map(|tick| frame(show, 5, tick, COLS).light).fold(0.0_f32, f32::max);
            assert!(peak >= 0.85, "{show:?} never lights a cell nearly to the full in six seconds: {peak}");
        }
    }

    #[test]
    fn two_panes_do_not_play_in_step_for_the_kinds_that_have_a_seed() {
        for show in [Show::Comet, Show::Critters, Show::Starfall, Show::Orbit, Show::Glyphs, Show::Bars] {
            assert!((0..24).any(|tick| frame(show, 3, tick, COLS) != frame(show, 4, tick, COLS)), "{show:?}: two seeds give one picture");
        }
    }

    #[test]
    fn the_kinds_look_different_from_each_other() {
        let pictures: Vec<Vec<f32>> = Show::ALL.iter().map(|&show| frame(show, 5, 20, COLS).light).collect();
        for (a, first) in pictures.iter().enumerate() {
            for (b, second) in pictures.iter().enumerate().skip(a + 1) {
                assert_ne!(first, second, "{:?} and {:?} draw the same picture", Show::ALL[a], Show::ALL[b]);
            }
        }
    }

    #[test]
    fn the_end_that_is_the_handles_is_brighter_than_the_far_end_for_the_kinds_that_run_to_it() {
        for show in [Show::Comet, Show::Wave, Show::Pulse, Show::Starfall, Show::Bars] {
            // Over a second of pictures, so that no passing wave is missed at the one moment.
            let mut far = 0.0;
            let mut near = 0.0;
            for tick in 0..TICKS_A_SECOND * 3 {
                let picture = frame(show, 9, tick, COLS);
                for row in 0..ROWS {
                    far += (0..COLS / 3).map(|col| picture.at(col, row)).sum::<f32>();
                    near += (COLS - COLS / 3..COLS).map(|col| picture.at(col, row)).sum::<f32>();
                }
            }
            assert!(near > far, "{show:?}: the third at the handle ({near}) is not brighter than the far third ({far})");
        }
    }

    #[test]
    fn the_columns_follow_the_width_between_the_least_and_the_most() {
        assert_eq!(columns_for(264.0, 8.0), 33);
        assert_eq!(columns_for(10.0, 8.0), LEAST_COLS);
        assert_eq!(columns_for(5000.0, 8.0), MOST_COLS);
    }
}
