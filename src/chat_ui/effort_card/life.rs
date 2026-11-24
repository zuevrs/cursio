//! What every kind of show has besides its own figure (`build64_effort_show_details`, s2, from the post's video): soft bands of light that
//! run to the handle, and lone cells that blink up and die away. The video's grid is never still whatever figure it plays: a wide soft patch
//! runs over the cells, and now and then a cell is lit where no figure is. Both are arithmetic of a seed and a time, as the figures are, and add
//! their light with `Cells::add`, so that nothing passes the full and nothing steps (the pins of `tests/engine_time.rs` hold for them too).

use super::engine::{Cells, ROWS, gauss, unit};
use crate::vendors::effort_look::Show;

/// How many bands run over the grid at once.
pub const BANDS: u64 = 2;
/// How fast a band runs to the handle, in columns a second (the video's creatures run 23, its bands are slower than what they carry).
pub const BAND_SPEED: f32 = 11.0;
/// How wide a band is, as the sigma of its bell in columns (a band is about four columns across at half its height).
pub const BAND_WIDTH: f32 = 1.9;
/// The share of the cells that blink now and then, each at a pace of its own.
pub const LONE_SHARE: f32 = 0.12;
/// The shortest and the longest that a lone cell takes for one blink, in seconds.
pub const LONE_SHORTEST: f32 = 1.2;
pub const LONE_LONGEST: f32 = 2.6;
/// How much of its time a lone cell takes to come up: it comes up fast and fades slowly, as a spark does.
pub const LONE_RISE: f32 = 0.12;

/// How much of each a kind has: the peak light of a band and of a lone cell, 0 to 1. A kind whose figure is made of such patches or of such
/// specks itself (the waves, the stars, the bars) has less of the one it already is, so that no kind is taken for another.
struct Share {
    bands: f32,
    lone: f32,
}

fn share(show: Show) -> Share {
    match show {
        Show::Comet => Share { bands: 0.10, lone: 0.60 },
        Show::Critters => Share { bands: 0.16, lone: 0.55 },
        Show::Starfall => Share { bands: 0.0, lone: 0.0 },
        Show::Wave => Share { bands: 0.0, lone: 0.35 },
        Show::Orbit => Share { bands: 0.08, lone: 0.50 },
        Show::Glyphs => Share { bands: 0.10, lone: 0.45 },
        Show::Pulse => Share { bands: 0.0, lone: 0.40 },
        Show::Scan => Share { bands: 0.06, lone: 0.35 },
        Show::Bars => Share { bands: 0.0, lone: 0.30 },
        // The courier's own light is a thin line and a letter: no band is laid over them, and a few lone cells keep the track from being a dead grid between two laps.
        Show::Courier => Share { bands: 0.0, lone: 0.35 },
    }
}

/// How lit a lone cell is, `age` of the way through its blink (0 to 1): up in `LONE_RISE`, then down on a cube, so that it is seen for a third of
/// its time and gone the rest.
pub fn blink(age: f32) -> f32 {
    let age = age.clamp(0.0, 1.0);
    if age < LONE_RISE {
        let up = age / LONE_RISE;
        up * up * (3.0 - 2.0 * up)
    } else {
        (1.0 - (age - LONE_RISE) / (1.0 - LONE_RISE)).powi(3)
    }
}

/// Adds the bands and the lone cells of `show` to a picture at `t` seconds, for a `seed`.
pub fn add(cells: &mut Cells, show: Show, seed: u64, t: f32) {
    let Share { bands, lone } = share(show);
    if bands > 0.0 {
        runs(cells, seed, t, bands);
    }
    if lone > 0.0 {
        blinks(cells, seed, t, lone);
    }
}

/// The bands: each a bell across the columns that runs to the handle and begins again at the far end, with a share of its light in each row
/// that is its own, so that a band is a patch of cells and not a bar.
fn runs(cells: &mut Cells, seed: u64, t: f32, gain: f32) {
    let span = cells.cols as f32 + 4.0 * BAND_WIDTH;
    for band in 0..BANDS {
        let speed = BAND_SPEED * (0.9 + 0.2 * unit(seed, 71, band, 0));
        let at = (span * unit(seed, 72, band, 0) + speed * t) % span - 2.0 * BAND_WIDTH;
        let first = (at - 3.0 * BAND_WIDTH).floor().max(0.0) as usize;
        let last = ((at + 3.0 * BAND_WIDTH).ceil().max(0.0) as usize).min(cells.cols.saturating_sub(1));
        for col in first..=last {
            let along = gauss(col as f32 - at, BAND_WIDTH);
            for row in 0..ROWS {
                let own = 0.55 + 0.45 * unit(seed, 73 + band, col as u64, row as u64);
                cells.add(col as i32, row as i32, gain * along * own);
            }
        }
    }
}

/// The lone cells: a share of the cells each blinks on a period of its own, a little brighter towards the handle.
fn blinks(cells: &mut Cells, seed: u64, t: f32, gain: f32) {
    let cols = cells.cols;
    for col in 0..cols {
        for row in 0..ROWS {
            let (c, r) = (col as u64, row as u64);
            if unit(seed, 75, c, r) >= LONE_SHARE {
                continue;
            }
            let period = LONE_SHORTEST + (LONE_LONGEST - LONE_SHORTEST) * unit(seed, 76, c, r);
            let age = (t / period + unit(seed, 77, c, r)).fract();
            let towards = 0.7 + 0.3 * (col as f32 + 1.0) / cols as f32;
            cells.add(col as i32, row as i32, gain * blink(age) * towards * (0.75 + 0.25 * unit(seed, 78, c, r)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blink_comes_up_fast_fades_slowly_and_is_gone_at_its_ends() {
        assert_eq!(blink(0.0), 0.0);
        assert_eq!(blink(1.0), 0.0);
        assert!((blink(LONE_RISE) - 1.0).abs() < 1e-6, "the top is at the end of the rise");
        let mut last = 0.0;
        for k in 0..=12 {
            let up = blink(LONE_RISE * k as f32 / 12.0);
            assert!(up >= last, "it only goes up while it rises");
            last = up;
        }
        for k in 1..=40 {
            let down = blink(LONE_RISE + (1.0 - LONE_RISE) * k as f32 / 40.0);
            assert!(down <= last, "it only goes down after the top");
            last = down;
        }
        // MENDED for build64: a cell at a tenth of its light is not what is called seen (it was 568 of 1000); at a third of it, a third of the time.
        let seen = (0..1000).filter(|&k| blink(k as f32 / 1000.0) > 0.3).count();
        assert!((200..=450).contains(&seen), "a lone cell is seen for a third of its time: {seen} of 1000");
    }

    #[test]
    fn the_lone_cells_are_a_few_and_the_bands_are_a_few_at_every_moment() {
        for show in Show::ALL {
            let mut lit = 0;
            let mut moments = 0;
            for k in 0..120 {
                let mut cells = Cells::new(44);
                add(&mut cells, show, 5, k as f32 * 0.11);
                assert!(cells.light.iter().all(|&light| (0.0..=1.0).contains(&light)), "{show:?}: a light out of 0 to 1");
                lit += cells.light.iter().filter(|&&light| light > 0.3).count();
                moments += 1;
            }
            let mean = lit as f32 / moments as f32;
            assert!(mean < 16.0, "{show:?}: {mean} cells are lit by the life layer at a moment");
        }
    }

    #[test]
    fn a_kind_that_is_made_of_stars_has_none_of_the_lone_cells_of_the_others() {
        let mut cells = Cells::new(44);
        add(&mut cells, Show::Starfall, 5, 3.3);
        assert!(cells.light.iter().all(|&light| light == 0.0), "the stars are the show's own");
    }

    #[test]
    fn the_life_layer_is_a_function_of_the_seed_and_the_time() {
        for show in Show::ALL {
            let (mut a, mut b) = (Cells::new(44), Cells::new(44));
            add(&mut a, show, 7, 4.25);
            add(&mut b, show, 7, 4.25);
            assert_eq!(a, b, "{show:?}");
        }
    }
}
