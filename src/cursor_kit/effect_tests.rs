//! The named looks of a cursor's trail as data (`cursor_trail_style`): that each effect is made of shapes that lie between the two cells, that it grows fainter as it ages, that
//! the end the cursor left comes after it and that nothing is left when its life is over. How the shapes look (their colours, how strong they are) is not held here.

use super::effect::*;
use super::trail;
use crate::config::TrailStyle;
use crate::theme::{Appearance, Theme, to_hsla};
use gpui_kit::Hsla;
use std::time::Duration;

const CELL: (f32, f32) = (8.0, 17.0);

/// The cell at a column and a row of a pane whose first cell is at (10, 20).
fn cell(column: usize, row: usize) -> Rect {
    Rect { x: 10.0 + column as f32 * CELL.0, y: 20.0 + row as f32 * CELL.1, w: CELL.0, h: CELL.1 }
}

fn inks() -> Inks {
    Inks::of(&Theme::new(Appearance::Dark).term)
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The styles that are effects, and not the cells.
fn effects() -> impl Iterator<Item = TrailStyle> {
    TrailStyle::ALL.into_iter().filter(|style| *style != TrailStyle::Cells)
}

/// The styles that run as a band from the old cell to the new one.
const BANDS: [TrailStyle; 6] = [TrailStyle::Warp, TrailStyle::Comet, TrailStyle::Blaze, TrailStyle::BlazeTapered, TrailStyle::Rainbow, TrailStyle::Gradient];

/// The box that holds all the shapes: left, top, right, bottom.
fn extent(pieces: &[Piece]) -> (f32, f32, f32, f32) {
    pieces
        .iter()
        .flat_map(|piece| piece.corners.iter())
        .fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(left, top, right, bottom), &(x, y)| (left.min(x), top.min(y), right.max(x), bottom.max(y)))
}

fn apart(a: Pt, b: Pt) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

#[test]
fn an_effect_lives_for_a_moment_and_the_cells_keep_the_life_they_always_had() {
    assert_eq!(TrailStyle::Cells.life(), trail::LIFE);
    for style in effects() {
        let life = style.life();
        assert!(life > Duration::ZERO && life < Duration::from_secs(1), "{style:?} lives {life:?}: a trail is a hint of where the cursor was");
    }
}

#[test]
fn nothing_is_drawn_for_the_cells_and_nothing_once_the_life_of_an_effect_is_over() {
    let (from, to) = (cell(2, 1), cell(30, 6));
    for style in TrailStyle::ALL {
        let life = style.life();
        assert!(pieces(style, from, to, life, &inks()).is_empty(), "{style:?} at the end of its life");
        assert!(pieces(style, from, to, life * 3, &inks()).is_empty(), "{style:?} long after it");
    }
    for age in [0, 40, 100, 150] {
        assert!(pieces(TrailStyle::Cells, from, to, ms(age), &inks()).is_empty(), "the cells are the cells of `trail.rs` and no shape: {age} ms");
    }
}

#[test]
fn every_effect_draws_something_from_the_jump_to_the_last_tenth_of_its_life() {
    let (from, to) = (cell(2, 1), cell(30, 6));
    for style in effects() {
        for tenth in 0..10u32 {
            let age = (style.life() * tenth / 10).max(ms(1));
            assert!(!pieces(style, from, to, age, &inks()).is_empty(), "{style:?} at {age:?}");
        }
    }
}

#[test]
fn a_band_covers_the_old_cell_at_first_and_ends_at_the_front_edge_of_the_new_one() {
    // A jump along one row to the right, so that the shapes are in line with the cells.
    let (from, to) = (cell(2, 3), cell(30, 3));
    for style in BANDS {
        let (left, top, right, bottom) = extent(&pieces(style, from, to, ms(1), &inks()));
        assert!(left >= from.x - 0.01 && left < from.x + 3.0, "{style:?}: it begins at the old cell: {left}");
        assert!((right - (to.x + to.w)).abs() < 0.01, "{style:?}: it ends at the front edge of the new cell: {right}");
        assert!(top >= to.y - 0.01 && bottom <= to.y + to.h + 0.01, "{style:?}: it is no higher than a cell: {top} to {bottom}");
    }
}

#[test]
fn the_end_that_the_cursor_left_comes_after_it_and_the_front_stays_at_the_new_cell() {
    let (from, to) = (cell(2, 3), cell(30, 3));
    for style in BANDS {
        let mut last_left = f32::MIN;
        for tenth in 0..9u32 {
            let age = style.life() * tenth / 10 + ms(1);
            let (left, _, right, _) = extent(&pieces(style, from, to, age, &inks()));
            assert!(left >= last_left - 0.001, "{style:?} at {age:?}: the back went back, {left} after {last_left}");
            assert!((right - (to.x + to.w)).abs() < 0.01, "{style:?} at {age:?}: the front moved: {right}");
            last_left = left;
        }
        assert!(last_left > from.x + 100.0, "{style:?}: most of the way is made by the last tenths: {last_left}");
    }
}

#[test]
fn an_effect_grows_fainter_as_it_ages() {
    let (from, to) = (cell(2, 3), cell(30, 3));
    for style in effects() {
        let ladder: Vec<f32> = (0..10u32)
            .map(|tenth| {
                let age = (style.life() * tenth / 10).max(ms(1));
                pieces(style, from, to, age, &inks()).iter().map(Piece::strongest).fold(0.0, f32::max)
            })
            .collect();
        assert!(ladder.windows(2).all(|pair| pair[1] <= pair[0] + 1e-6), "{style:?} is not fainter at each tenth: {ladder:?}");
        assert!(ladder[9] < ladder[0], "{style:?} ends fainter than it began: {ladder:?}");
    }
}

#[test]
fn a_warp_is_the_cursor_stretched_with_the_corners_it_went_toward_already_there() {
    let (from, to) = (cell(2, 3), cell(30, 3));
    let warp = |age: u64| pieces(TrailStyle::Warp, from, to, ms(age), &inks())[0].corners.clone();
    let first = warp(1);
    assert_eq!(first.len(), 4, "a quadrilateral");
    // Along a row to the right the two right corners are the new cell's own at once, and the two left ones are still near the old cell's.
    assert_eq!((first[1], first[2]), ((to.x + to.w, to.y), (to.x + to.w, to.y + to.h)));
    assert!(first[0].0 < from.x + 3.0 && first[3].0 < from.x + 3.0, "{first:?}");
    // The left corners come after: at three quarters of the life they have nearly arrived.
    let late = warp(150);
    assert!(late[0].0 > to.x - 0.1 * (to.x - from.x) && late[3].0 > to.x - 0.1 * (to.x - from.x), "{late:?}");
    // And straight down a column the two bottom corners are the new cell's own.
    let (above, below) = (cell(5, 2), cell(5, 9));
    let down = pieces(TrailStyle::Warp, above, below, ms(1), &inks())[0].corners.clone();
    assert_eq!((down[2], down[3]), ((below.x + below.w, below.y + below.h), (below.x, below.y + below.h)));
}

#[test]
fn a_comet_is_pointed_at_its_back_and_the_other_bands_are_as_wide_as_they_are_made() {
    let (from, to) = (cell(2, 3), cell(30, 3));
    // (style, the width of the back as a share of the front's): the front of a band is as wide as a cell is high along a row, a comet's as much less as it is made soft.
    for (style, share, front_share) in [(TrailStyle::Comet, 0.02, 0.84), (TrailStyle::Blaze, 1.0, 1.0), (TrailStyle::BlazeTapered, 0.15, 1.0), (TrailStyle::Gradient, 1.0, 1.0)] {
        let band = &pieces(style, from, to, ms(5), &inks())[0].corners;
        let (back, front) = (apart(band[0], band[3]), apart(band[1], band[2]));
        assert!((front - CELL.1 * front_share).abs() < 0.01, "{style:?}: the front is {front_share} of a cell high: {front}");
        assert!((back / front - share).abs() < 0.001, "{style:?}: the back is {share} of the front, not {}", back / front);
    }
}

#[test]
fn the_band_of_a_diagonal_jump_is_as_wide_as_a_cell_is_across_its_way() {
    // At 45 degrees a square of 10 reaches 10 * 0.7071 from its middle each way across the line, so the band is 14.14 wide.
    let square = |x: f32, y: f32| Rect { x, y, w: 10.0, h: 10.0 };
    let band = &pieces(TrailStyle::Gradient, square(0.0, 0.0), square(100.0, 100.0), ms(1), &inks())[0].corners;
    let front = apart(band[1], band[2]);
    assert!((front - 10.0 * 2f32.sqrt()).abs() < 0.01, "{front}");
}

#[test]
fn a_rainbow_has_a_slice_for_each_hue_in_order_along_the_jump_and_no_gap_between_them() {
    let (from, to) = (cell(2, 3), cell(30, 3));
    let inks = inks();
    let slices = pieces(TrailStyle::Rainbow, from, to, ms(60), &inks);
    assert_eq!(slices.len(), inks.hues.len(), "one for each hue");
    let mut boxes = Vec::new();
    for (slice, hue) in slices.iter().zip(inks.hues) {
        let Fill::Flat(ink) = slice.fill else { panic!("a slice is of one colour") };
        assert_eq!((ink.h, ink.s, ink.l), (hue.h, hue.s, hue.l), "the hue of the slice");
        boxes.push(extent(std::slice::from_ref(slice)));
    }
    for pair in boxes.windows(2) {
        assert!(pair[1].0 > pair[0].0, "the slices run from the back to the front: {pair:?}");
        assert!(pair[1].0 <= pair[0].2 + 0.001, "no gap between a slice and the next: {pair:?}");
    }
    let whole = extent(&slices);
    assert!((whole.2 - (to.x + to.w)).abs() < 0.01, "the last ends at the front of the band");
}

#[test]
fn a_ramp_runs_the_way_the_cursor_went() {
    let ways = [(cell(2, 3), cell(30, 3), (1.0, 0.0)), (cell(30, 3), cell(2, 3), (-1.0, 0.0)), (cell(5, 10), cell(5, 2), (0.0, -1.0)), (cell(5, 2), cell(5, 10), (0.0, 1.0))];
    for (from, to, want) in ways {
        let Fill::Ramp { from: tail, to: head, way } = pieces(TrailStyle::Comet, from, to, ms(1), &inks())[0].fill else { panic!("a comet is a ramp") };
        assert!((way.0 - want.0).abs() < 1e-3 && (way.1 - want.1).abs() < 1e-3, "{from:?} to {to:?}: {way:?}");
        assert!(tail.a < head.a, "the comet is clear at its back and strongest at its head");
    }
}

#[test]
fn the_flare_stands_round_the_new_cell_and_the_ghost_on_the_old_one() {
    let (from, to) = (cell(2, 3), cell(30, 6));
    let flare = extent(&pieces(TrailStyle::BlazeNoTrail, from, to, ms(100), &inks()));
    assert!(flare.0 < to.x && flare.1 < to.y && flare.2 > to.x + to.w && flare.3 > to.y + to.h, "round the new cell: {flare:?}");
    assert!(flare.0 > from.x + from.w, "and nowhere near the old one: {flare:?}");
    let ghost = extent(&pieces(TrailStyle::Frozen, from, to, ms(100), &inks()));
    assert_eq!(ghost, (from.x, from.y, from.x + from.w, from.y + from.h), "the ghost is the old cell as it was");
}

#[test]
fn a_sweep_is_wiped_from_the_old_cell_toward_the_new_one_and_then_goes_out() {
    let (from, to) = (cell(2, 3), cell(30, 3));
    let life = TrailStyle::Sweep.life().as_millis() as u64;
    let reach = |age: u64| extent(&pieces(TrailStyle::Sweep, from, to, ms(age), &inks())).2;
    assert!(reach(20) < reach(60) && reach(60) < reach(120), "the edge of the light goes on toward the new cell");
    assert!((reach(life / 2 - 1) - (to.x + to.w)).abs() < 8.0, "and has come to it by the middle of its life");
    let strongest = |age: u64| pieces(TrailStyle::Sweep, from, to, ms(age), &inks()).iter().map(Piece::strongest).fold(0.0, f32::max);
    assert!((strongest(20) - strongest(100)).abs() < 1e-6, "the light is as strong while it is wiped as when it began");
    assert!(strongest(life - 30) < strongest(100), "and goes out after");
}

#[test]
fn the_inks_are_the_cursors_own_with_a_deeper_shade_and_a_paler_one_and_the_palettes_bright_hues() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let palette = Theme::new(appearance).term;
        let inks = Inks::of(&palette);
        assert_eq!(inks.cursor, to_hsla(palette.cursor));
        assert!(inks.deep.l <= inks.cursor.l && inks.pale.l >= inks.cursor.l, "{appearance:?}: a deeper shade is no lighter and a paler one no darker");
        let own: Vec<Hsla> = palette.ansi.iter().map(|colour| to_hsla(*colour)).collect();
        for hue in inks.hues {
            assert!(own.contains(&hue), "{hue:?} is none of the palette's sixteen");
        }
    }
}

#[test]
fn a_frame_is_asked_for_at_each_step_of_a_life_and_the_last_is_its_end() {
    for style in TrailStyle::ALL {
        let life = style.life();
        let (mut age, mut frames) = (Duration::ZERO, 0);
        while let Some(wait) = trail::next_frame_within(life, age) {
            age += wait;
            frames += 1;
            assert!(frames < 200, "{style:?} never ends");
        }
        assert_eq!(age, life, "{style:?}: the last frame is the one at the end of its life");
        assert!(trail::next_frame_within(life, life).is_none() && trail::next_frame_within(life, life * 2).is_none(), "{style:?}: none after it");
    }
}

#[test]
fn the_cursors_keys_carry_the_look_to_a_pane() {
    let mut config = crate::config::Config::default();
    assert_eq!(super::Keys::of(&config.terminal).style, TrailStyle::Cells, "a file that says nothing keeps the cells");
    for style in TrailStyle::ALL {
        config.terminal.cursor_trail_style = style;
        assert_eq!(super::Keys::of(&config.terminal).style, style);
    }
}
