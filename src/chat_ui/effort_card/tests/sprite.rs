//! The pixel creature of Claude's handle (`build86_effort_like_the_video`, e1): where its cells stand on the device's pixels, the rectangles they are drawn as,
//! and the smear it leaves while it is carried. The figure's own rows are data of the look (`vendors::effort_look::CREATURE`), read here as the video draws them.

use crate::chat_ui::effort_card::drag;
use crate::chat_ui::effort_card::sprite::*;
use crate::vendors::effort_look::{CREATURE, Sprite};

/// The figure as text, `#` a body cell and `E` an eye, one line for each row: what the video shows, seen as a person reads it.
fn drawn(sprite: &Sprite) -> Vec<String> {
    (0..sprite.body.len())
        .map(|row| {
            (0..sprite.cols)
                .map(|col| {
                    let bit = 1u16 << (15 - col);
                    if sprite.eyes[row] & bit != 0 {
                        'E'
                    } else if sprite.body[row] & bit != 0 {
                        '#'
                    } else {
                        '.'
                    }
                })
                .collect()
        })
        .collect()
}

#[test]
fn the_creature_is_the_videos_sixteen_cells_by_ten_with_two_eyes_an_arm_and_four_legs() {
    // Measured on the post's frames (`hi_30fps`, 0.5 s to 1.3 s): a cell is 3.3 pixels of a recording of 2.0189 pixels to the point, the body is 12 cells
    // across and 8 high, the arm sticks out 2 cells at each side over two rows, each eye is one cell wide and two high, and the legs are four single cells.
    assert_eq!(
        drawn(&CREATURE),
        [
            "..############..",
            "..############..",
            "..##E######E##..",
            "..##E######E##..",
            "################",
            "################",
            "..############..",
            "..############..",
            "...#.#....#.#...",
            "...#.#....#.#...",
        ]
    );
    assert_eq!((CREATURE.cols, CREATURE.body.len(), CREATURE.eyes.len()), (16, 10, 10));
}

#[test]
fn the_creature_is_the_same_on_its_left_and_its_right() {
    for (row, line) in drawn(&CREATURE).iter().enumerate() {
        let back: String = line.chars().rev().collect();
        assert_eq!(*line, back, "row {row} is not the mirror of itself");
    }
}

#[test]
fn the_eyes_are_in_the_body_and_no_bit_is_set_past_the_last_column() {
    for sprite in [&CREATURE] {
        let past = (!0u16).checked_shr(u32::from(sprite.cols)).unwrap_or(0);
        for row in 0..sprite.body.len() {
            assert_eq!(sprite.eyes[row] & !sprite.body[row], 0, "row {row}: an eye outside the body");
            assert_eq!((sprite.body[row] | sprite.eyes[row]) & past, 0, "row {row}: a cell past the {} columns", sprite.cols);
        }
    }
}

#[test]
fn the_cells_are_the_fewest_rectangles_that_hold_exactly_the_cells_of_the_rows() {
    let all = blocks(CREATURE.body, CREATURE.cols);
    // The body, the arm and the four legs are seven rectangles, and the eyes are two.
    assert_eq!(all.len(), 7, "{all:?}");
    let cells: u32 = all.iter().map(|b| u32::from(b.cols) * u32::from(b.rows)).sum();
    let bits: u32 = CREATURE.body.iter().map(|row| row.count_ones()).sum();
    assert_eq!(cells, bits, "the rectangles hold every cell once");
    for block in &all {
        for row in block.row..block.row + block.rows {
            for col in block.col..block.col + block.cols {
                assert!(CREATURE.body[row as usize] & (1 << (15 - col)) != 0, "{block:?} holds a cell that is not there");
            }
        }
    }
    assert_eq!(blocks(CREATURE.eyes, CREATURE.cols).len(), 2, "two eyes, each one rectangle of one cell by two");
    assert!(blocks(CREATURE.eyes, CREATURE.cols).iter().all(|eye| (eye.cols, eye.rows) == (1, 2)));
    assert!(blocks(&[], 16).is_empty() && blocks(&[0, 0], 16).is_empty(), "no cells, no rectangles");
    assert_eq!(blocks(&[0xFFFF, 0xFFFF], 16), [Block { col: 0, row: 0, cols: 16, rows: 2 }], "two whole rows are one");
}

#[test]
fn a_cell_is_a_whole_number_of_pixels_two_at_one_to_one_three_at_two_and_never_none() {
    assert_eq!(cell_pixels(1.0, 1.0), 2.0, "1.64 points are 2 pixels at 1x");
    assert_eq!(cell_pixels(1.0, 2.0), 3.0, "and 3.28 are 3 at 2x: 3.3 pixels of the video");
    assert_eq!(cell_pixels(1.0, 3.0), 5.0);
    assert_eq!(cell_pixels(0.5, 1.0), 1.0, "a critter of half the size is a pixel a cell at 1x");
    assert_eq!(cell_pixels(0.5, 2.0), 2.0);
    for scale in [0.5_f32, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0] {
        for unit in [0.25_f32, 0.5, 1.0] {
            let cell = cell_pixels(unit, scale);
            assert!(cell >= 1.0 && cell.fract() == 0.0, "unit {unit} at {scale}x: {cell}");
        }
    }
}

#[test]
fn every_edge_of_every_rectangle_is_a_whole_device_pixel_where_the_figure_stands() {
    // A quad with an edge inside a pixel is smoothed over two, and the creature would be a blur of squares: the origin is rounded and the cells are whole.
    for scale in [1.0_f32, 2.0, 1.5, 3.0] {
        for centre in [(100.0_f32, 50.0_f32), (100.37, 50.61), (-3.3, 0.2), (333.333, 77.777)] {
            let at = cells(&CREATURE, 1.0, scale, centre);
            assert_eq!((at.left.fract(), at.top.fract(), at.cell.fract()), (0.0, 0.0, 0.0), "{scale}x at {centre:?}: {at:?}");
            for block in blocks(CREATURE.body, CREATURE.cols).into_iter().chain(blocks(CREATURE.eyes, CREATURE.cols)) {
                let (x, y, w, h) = at.rect(block);
                for edge in [x, y, x + w, y + h] {
                    let pixels = edge * scale;
                    assert!((pixels - pixels.round()).abs() < 1e-3, "{scale}x at {centre:?}: an edge at {pixels} pixels of {block:?}");
                }
            }
        }
    }
}

#[test]
fn the_figure_is_centred_on_the_handle_to_within_a_pixel_and_is_the_size_the_cells_make() {
    for scale in [1.0_f32, 2.0] {
        let at = cells(&CREATURE, 1.0, scale, (150.0, 40.0));
        let (width, height) = at.size(CREATURE.cols, CREATURE.body.len());
        let (x, y, _, _) = at.rect(Block { col: 0, row: 0, cols: 1, rows: 1 });
        assert!((x + width / 2.0 - 150.0).abs() <= 0.5 / scale + 1e-3 && (y + height / 2.0 - 40.0).abs() <= 0.5 / scale + 1e-3, "{scale}x: {x} {y} {width} {height}");
        let wanted = if scale == 1.0 { (32.0, 20.0) } else { (24.0, 15.0) };
        assert_eq!((width, height), wanted, "{scale}x: the creature is 32 by 20 points at 1x and 24 by 15 at 2x (the video's is 26.3 by 16.4)");
    }
}

#[test]
fn a_copy_of_the_smear_is_moved_by_whole_pixels_as_the_figure_is() {
    for scale in [1.0_f32, 2.0] {
        let at = cells(&CREATURE, 1.0, scale, (150.3, 40.7));
        for cells_back in [0.0_f32, 1.3, 2.6, 7.8, 19.0] {
            let moved = at.moved(-cells_back);
            assert_eq!((moved.left.fract(), moved.top, moved.cell), (0.0, at.top, at.cell));
            let pixels = (at.left - moved.left).abs();
            assert!((pixels - cells_back * at.cell).abs() <= 0.5, "{scale}x: {cells_back} cells back is {pixels} pixels");
        }
    }
}

#[test]
fn a_handle_that_goes_slowly_leaves_no_smear_and_a_flick_the_longest_that_is_still_the_creature() {
    assert!(smear(0.0).is_empty() && smear(drag::TRAIL_FROM).is_empty() && smear(-drag::TRAIL_FROM).is_empty(), "slow: whole");
    let most = smear(10_000.0);
    let reach = most.first().expect("a flick is smeared").back;
    assert!(reach <= SMEAR_MOST && reach > SMEAR_MOST - SMEAR_SPACING, "the farthest copy is {reach} cells back");
    // The figure and its smear are at most 2.2 times as long as the figure is (the video's longest is about that).
    let figure = f32::from(CREATURE.cols);
    assert!((figure + reach) / figure <= 2.2 + 1e-3, "{}", (figure + reach) / figure);
    assert!(smear(100_000.0) == most, "a faster flick does not make a longer smear than the longest");
    assert!(smear(-10_000.0) == most, "either way");
}

#[test]
fn the_smear_of_a_drag_is_what_the_handle_covers_in_the_videos_thirteen_milliseconds_a_few_cells_not_the_longest() {
    // A hand's drag of 800 points a second covers 10.4 points in 13 ms, 6.3 cells of 1.64: the figure and its smear are 1.4 times its own length, where the
    // video's drag frames are 1.15 to 1.3 and its flick 2.2.
    for speed in [400.0_f32, 800.0, 1200.0, 2400.0] {
        let wanted = speed * SMEAR_SECONDS / CELL_POINTS;
        let reach = smear(speed).first().expect("a drag is smeared").back;
        assert!(reach <= wanted && reach > wanted - SMEAR_SPACING, "{speed} points a second: the farthest copy is {reach} cells back, the pace covers {wanted}");
    }
    let drag_at_800 = smear(800.0).first().expect("smeared").back;
    assert!((16.0 + drag_at_800) / 16.0 < 1.6, "a hand's drag does not make the creature twice its length: {drag_at_800} cells");
}

#[test]
fn the_copies_are_one_and_three_tenths_of_a_cell_apart_the_farthest_first_and_each_further_is_fainter() {
    for speed in [300.0_f32, 600.0, 1200.0] {
        let all = smear(speed);
        assert!(!all.is_empty(), "{speed}");
        for pair in all.windows(2) {
            assert!(pair[0].back > pair[1].back, "the farthest first, so that the nearer ones are drawn over it");
            assert!((pair[0].back - pair[1].back - SMEAR_SPACING).abs() < 1e-4, "{speed}: copies 1.3 cells apart");
            assert!(pair[0].alpha < pair[1].alpha, "{speed}: the further, the fainter");
        }
        assert!(all.iter().all(|ghost| (0.05..=0.5).contains(&ghost.alpha)), "{speed}: {all:?}");
        assert!((all.last().expect("some").back - SMEAR_SPACING).abs() < 1e-4, "the nearest copy is one step behind the figure");
    }
}

#[test]
fn the_smear_grows_with_the_speed_and_never_shrinks_as_a_handle_speeds_up() {
    let mut last = 0usize;
    for k in 0..=80 {
        let speed = k as f32 * 40.0;
        let count = smear(speed).len();
        assert!(count >= last, "{speed}: {count} copies after {last}");
        last = count;
    }
    assert!(last >= 12, "the fastest smear is a dozen copies and more: {last}");
}
