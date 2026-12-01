//! The colours that the parts of a drawing have (`scene_tones::tones_of_parts`): each read in the blocks of the canvas, with what it covers of each, and not in blocks of its own picture.

use super::*;
use crate::chat_ui::scene_paint::{share_for, tones_of};
use crate::theme::{Appearance, Theme};

const WHITE: [u8; 4] = [255, 255, 255, 255];
const DARK: [u8; 4] = [10, 10, 10, 255];

/// A picture of one colour, as the window holds the pixels: blue, green, red and alpha.
fn flat(width: usize, height: usize, bgra: [u8; 4]) -> Vec<u8> {
    bgra.iter().copied().cycle().take(width * height * 4).collect()
}

fn part(bgra: &[u8], width: usize, height: usize, frame: [f32; 4]) -> Part<'_> {
    Part { bgra, width, height, frame }
}

/// The frame of a rectangle of the canvas made of whole blocks (sixteen across, twelve down): `across` by `down` of them from block `(col, row)`.
fn blocks(col: f32, row: f32, across: f32, down: f32) -> [f32; 4] {
    [col / 16.0, row / 12.0, across / 16.0, down / 12.0]
}

#[test]
fn a_part_that_is_one_block_of_the_canvas_is_that_block_with_its_colour_and_all_its_alpha() {
    let bytes = flat(24, 18, [200, 100, 50, 255]);
    let tones = tones_of_parts(&[part(&bytes, 24, 18, blocks(2.0, 3.0, 1.0, 1.0))]);
    assert_eq!(tones.len(), 1, "one block of the canvas");
    assert!((tones[0].a - 1.0).abs() < 1e-3, "it covers all of it: {}", tones[0].a);
    let rgb = tones[0].to_rgb();
    assert!((rgb.b - 200.0 / 255.0).abs() < 0.01 && (rgb.g - 100.0 / 255.0).abs() < 0.01 && (rgb.r - 50.0 / 255.0).abs() < 0.01, "the bytes are blue, green, red and alpha: {rgb:?}");
}

#[test]
fn a_small_bright_part_counts_for_what_it_covers_of_its_block_and_a_very_small_one_is_no_place() {
    // A fifth of a block across and down is a twenty-fifth of it.
    let bytes = flat(20, 20, WHITE);
    let tones = tones_of_parts(&[part(&bytes, 20, 20, [0.0, 0.0, 1.0 / 16.0 / 5.0, 1.0 / 12.0 / 5.0])]);
    assert_eq!(tones.len(), 1, "it is a place");
    assert!((tones[0].a - 0.04).abs() < 0.015, "a twenty-fifth of its block: {}", tones[0].a);
    // A tenth across and down is a hundredth of the block, which is less than a place is.
    assert!(tones_of_parts(&[part(&bytes, 20, 20, [0.0, 0.0, 1.0 / 16.0 / 10.0, 1.0 / 12.0 / 10.0])]).is_empty(), "a hundredth of a block is no place");
}

#[test]
fn a_crop_is_no_stronger_than_the_block_of_the_canvas_it_lies_in_which_is_what_its_own_blocks_made_it() {
    // A white square of ten pixels in a canvas of 320 by 180 (blocks of 20 by 15 pixels) covers a third of its block.
    let crop = flat(10, 10, WHITE);
    let frame = [100.0 / 320.0, 60.0 / 180.0, 10.0 / 320.0, 10.0 / 180.0];
    let on_the_canvas = tones_of_parts(&[part(&crop, 10, 10, frame)]);
    assert_eq!(on_the_canvas.len(), 1, "one block of the canvas");
    assert!((on_the_canvas[0].a - 1.0 / 3.0).abs() < 0.12, "a third of the block: {}", on_the_canvas[0].a);
    // Read in blocks of its own, the same crop is a hundred blocks of white at full strength.
    let alone = tones_of(&crop, 10, 10);
    assert!(alone.len() > 50 && alone.iter().all(|tone| tone.a > 0.99), "{} blocks of its own", alone.len());
    let dark = Theme::new(Appearance::Dark);
    assert!(share_for(&dark, &on_the_canvas) > share_for(&dark, &alone) + 0.2, "{} against {}", share_for(&dark, &on_the_canvas), share_for(&dark, &alone));
}

#[test]
fn each_part_is_a_place_of_its_own_and_a_canvas_tiled_by_parts_says_what_the_picture_it_makes_says() {
    // Two halves of a block are two places of half a block each: parts that lie side by side or over one another are not added up, as whole pictures are not.
    let half = flat(8, 18, WHITE);
    let tones = tones_of_parts(&[part(&half, 8, 18, [0.0, 0.0, 0.5 / 16.0, 1.0 / 12.0]), part(&half, 8, 18, [0.5 / 16.0, 0.0, 0.5 / 16.0, 1.0 / 12.0])]);
    assert_eq!(tones.len(), 2, "one place for each part");
    assert!(tones.iter().all(|tone| (tone.a - 0.5).abs() < 0.01), "half a block each: {:?}", tones.iter().map(|tone| tone.a).collect::<Vec<_>>());
    // A white half over a dark block: the dark part is a whole place and the white one half of one.
    let dark = flat(24, 18, DARK);
    let tones = tones_of_parts(&[part(&dark, 24, 18, blocks(4.0, 4.0, 1.0, 1.0)), part(&half, 8, 18, [4.0 / 16.0, 4.0 / 12.0, 0.5 / 16.0, 1.0 / 12.0])]);
    assert_eq!(tones.len(), 2);
    assert!((tones[0].a - 1.0).abs() < 1e-3 && (tones[1].a - 0.5).abs() < 0.01, "{:?}", tones.iter().map(|tone| tone.a).collect::<Vec<_>>());
    // The canvas in four parts and the same colour as one picture of it say the same to the words.
    let grey = [180, 180, 180, 255];
    let quarter = flat(32, 24, grey);
    let four: Vec<Part<'_>> = [[0.0, 0.0], [0.5, 0.0], [0.0, 0.5], [0.5, 0.5]].iter().map(|at| part(&quarter, 32, 24, [at[0], at[1], 0.5, 0.5])).collect();
    let parts = tones_of_parts(&four);
    let whole = tones_of(&flat(64, 48, grey), 64, 48);
    assert_eq!((parts.len(), whole.len()), (16 * 12, 16 * 12), "every block of the canvas");
    for look in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(look);
        assert_eq!(share_for(&theme, &parts), share_for(&theme, &whole), "{look:?}");
    }
}

#[test]
fn a_part_that_lets_some_through_is_read_with_the_alpha_it_has() {
    let faint = flat(24, 18, [255, 255, 255, 128]);
    let tones = tones_of_parts(&[part(&faint, 24, 18, blocks(0.0, 0.0, 1.0, 1.0))]);
    assert_eq!(tones.len(), 1);
    assert!((tones[0].a - 128.0 / 255.0).abs() < 0.02, "half the alpha: {}", tones[0].a);
    assert!((tones[0].to_rgb().r - 1.0).abs() < 0.01, "and the colour it has");
}

#[test]
fn only_what_lies_on_the_canvas_counts_and_a_part_that_lies_beyond_it_says_nothing() {
    let bytes = flat(24, 18, WHITE);
    // Half of a block's frame beyond the left edge: half of the block is covered.
    let tones = tones_of_parts(&[part(&bytes, 24, 18, [-0.5 / 16.0, 0.0, 1.0 / 16.0, 1.0 / 12.0])]);
    assert_eq!(tones.len(), 1);
    assert!((tones[0].a - 0.5).abs() < 0.05, "half of the block: {}", tones[0].a);
    for frame in [[1.5, 0.0, 0.1, 0.1], [0.0, -2.0, 0.1, 0.5], [-3.0, -3.0, 1.0, 1.0], [2.0, 2.0, 5.0, 5.0]] {
        assert!(tones_of_parts(&[part(&bytes, 24, 18, frame)]).is_empty(), "{frame:?} lies off the canvas");
    }
    // A frame that is much more than the canvas (a picture with a great bleed) and a picture of one pixel: every block, and no fault.
    let one = flat(1, 1, WHITE);
    assert_eq!(tones_of_parts(&[part(&one, 1, 1, [-5.0, -5.0, 11.0, 11.0])]).len(), 16 * 12);
}

#[test]
fn a_part_that_is_not_a_picture_or_has_no_frame_that_is_a_number_lies_over_nothing() {
    let bytes = flat(24, 18, WHITE);
    let frame = blocks(0.0, 0.0, 1.0, 1.0);
    assert!(tones_of_parts(&[]).is_empty());
    assert!(tones_of_parts(&[part(&bytes, 0, 18, frame), part(&bytes, 24, 0, frame)]).is_empty(), "no size");
    assert!(tones_of_parts(&[part(&bytes[..100], 24, 18, frame)]).is_empty(), "too few bytes for its size");
    assert!(tones_of_parts(&[part(&bytes, usize::MAX, usize::MAX, frame)]).is_empty(), "a size that overflows");
    for bad in [[f32::NAN, 0.0, 0.1, 0.1], [0.0, f32::INFINITY, 0.1, 0.1], [0.0, 0.0, 0.0, 0.1], [0.0, 0.0, 0.1, -0.1], [0.0, 0.0, f32::NEG_INFINITY, 0.1]] {
        assert!(tones_of_parts(&[part(&bytes, 24, 18, bad)]).is_empty(), "{bad:?}");
    }
}
