//! How the light of the grid falls along the track (`build86_effort_like_the_video`, e4): each look whose video window is measured has gains of its own
//! at the far end and at the handle (`paint::fall_of`), and the other kinds keep the old pair. The table is pinned here as data, and the direction of its
//! move is pinned on the show's own light (what the lab reads as luminance moves the same way, by a different amount: the doc of `fall_of` has the lab's
//! numbers), so that nobody turns a gain over without seeing why it is what it is.

use super::super::card::seed_of;
use super::super::engine::{self, ROWS};
use super::super::paint::{FALL_FAR, fall_of};
use crate::vendors::effort_look::Show;

/// The columns of a track of the card's width, as the card has them.
const COLS: usize = 36;

/// The mean light of the near third of the track over the far third, for `kind` with the gains `(far, near)`, over the second after the landing at
/// a frame each 100 ms and for the seeds of four agents (the same numbers go in for both gains, so the engine's own pattern cancels out of the comparison).
fn light_ratio(kind: Show, (far, near): (f32, f32)) -> f32 {
    let (mut near_sum, mut far_sum) = (0.0_f32, 0.0_f32);
    for who in ["claude", "dsh", "gemini", "cursor"] {
        for k in 0..=10 {
            let cells = engine::frame(kind, seed_of(who), 1.0 + k as f32 / 10.0, COLS);
            for col in 0..COLS {
                let gain = far + (near - far) * (col as f32 + 1.0) / COLS as f32;
                let light: f32 = (0..ROWS).map(|row| (cells.at(col, row) * gain).clamp(0.0, 1.0)).sum();
                if col < COLS / 3 {
                    far_sum += light;
                } else if col >= COLS - COLS / 3 {
                    near_sum += light;
                }
            }
        }
    }
    near_sum / far_sum
}

#[test]
fn the_four_looks_that_the_video_shows_have_the_gains_of_the_table_and_the_other_five_kinds_keep_the_old_pair() {
    for (kind, gains) in [(Show::Critters, (1.0, 0.7)), (Show::Comet, (0.0, 2.6)), (Show::Starfall, (1.3, 0.25)), (Show::Pulse, (1.6, 0.15))] {
        assert_eq!(fall_of(kind), gains, "{kind:?}");
    }
    for kind in [Show::Wave, Show::Orbit, Show::Glyphs, Show::Scan, Show::Bars] {
        assert_eq!(fall_of(kind), FALL_FAR, "{kind:?}");
    }
    assert_eq!(FALL_FAR, (0.70, 1.0));
}

#[test]
fn a_gain_is_never_below_nothing_and_never_over_what_a_dim_cell_could_use() {
    for kind in [Show::Critters, Show::Comet, Show::Starfall, Show::Pulse, Show::Wave, Show::Orbit, Show::Glyphs, Show::Scan, Show::Bars] {
        let (far, near) = fall_of(kind);
        assert!((0.0..=3.0).contains(&far) && (0.0..=3.0).contains(&near), "{kind:?}: {far} and {near}");
    }
}

#[test]
fn the_gains_move_the_light_the_way_the_video_does_from_what_the_show_made_of_it() {
    // The video's windows: Comet's near third is lit 2.2 times its far third (more than the show gave it), Claude's 1.6, Starfall's and Pulse's 1.1 (flat,
    // where the shows begin at the handle). `light_ratio` is the show's own light (not the pictures' luminance, which the lab reads): the old pair for
    // these kinds was (0.33, 1) for Comet and (0.47, 1) for Critters and no fall-off for the other two.
    let old = [(Show::Critters, (0.47, 1.0)), (Show::Comet, (0.33, 1.0)), (Show::Starfall, (1.0, 1.0)), (Show::Pulse, (1.0, 1.0))];
    for (kind, before) in old {
        let (was, now) = (light_ratio(kind, before), light_ratio(kind, fall_of(kind)));
        match kind {
            Show::Comet => assert!(now > was * 1.2, "Comet: near over far is {was:.2} and now {now:.2}: its video window is the most uneven of the four"),
            _ => assert!(now < was * 0.95, "{kind:?}: near over far is {was:.2} and now {now:.2}: the video's window is flatter than the show alone"),
        }
    }
}
