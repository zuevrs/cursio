//! The edge of a layer of a scene (`bled_bytes`, `bled`): a see-through texel beside one that can be seen takes its colour and stays see-through, so that the filter of the graphics card, which blends the
//! colours of the texels it reads as they were decoded, draws no dark line along a cut. The window side, with a real layer drawn, is in `bleed_window_tests`.

use super::*;

/// The colour that is seen in the pictures below, blue first and alpha last as the window holds a pixel, and a red to put beside it.
const GREEN: [u8; 4] = [30, 200, 20, 255];
const RED: [u8; 4] = [10, 20, 220, 255];

/// The pixels of a picture drawn as text, a row to a string: `.` is see-through black (what a program writes under nothing), `#` is the green, `r` the red, and `f` the red seen by 5 of 255.
fn drawn(rows: &[&str]) -> (Vec<u8>, usize, usize) {
    let width = rows[0].chars().count();
    let mut pixels = Vec::new();
    for row in rows {
        assert_eq!(row.chars().count(), width, "every row is as wide as the first");
        for mark in row.chars() {
            pixels.extend_from_slice(&match mark {
                '.' => [0, 0, 0, 0],
                '#' => GREEN,
                'r' => RED,
                'f' => [RED[0], RED[1], RED[2], 5],
                other => panic!("no texel is written `{other}`"),
            });
        }
    }
    (pixels, width, rows.len())
}

/// The texel at a column and a row.
fn texel(pixels: &[u8], width: usize, column: usize, row: usize) -> [u8; 4] {
    let at = (row * width + column) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

/// The green with nothing of it seen.
const GREEN_UNSEEN: [u8; 4] = [GREEN[0], GREEN[1], GREEN[2], 0];

#[test]
fn a_see_through_texel_beside_a_texel_that_is_seen_takes_its_colour_and_stays_see_through() {
    let (pixels, width, height) = drawn(&["..#.."]);
    let mended = bled_bytes(&pixels, width, height).expect("an edge to mend");
    assert_eq!(texel(&mended, width, 1, 0), GREEN_UNSEEN, "the texel on the left of it");
    assert_eq!(texel(&mended, width, 3, 0), GREEN_UNSEEN, "the texel on the right of it");
    assert_eq!(texel(&mended, width, 2, 0), GREEN, "the texel that is seen is as it was");
}

#[test]
fn only_the_texels_beside_one_that_is_seen_are_given_a_colour_for_a_filter_between_two_reaches_no_further() {
    let (pixels, width, height) = drawn(&["...#..."]);
    let mended = bled_bytes(&pixels, width, height).expect("an edge to mend");
    for far in [0, 1, 5, 6] {
        assert_eq!(texel(&mended, width, far, 0), [0, 0, 0, 0], "the texel in column {far} is not beside it");
    }
    for near in [2, 4] {
        assert_eq!(texel(&mended, width, near, 0), GREEN_UNSEEN, "the texel in column {near} is");
    }
}

#[test]
fn a_texel_that_touches_one_that_is_seen_at_a_corner_is_given_its_colour_too() {
    let (pixels, width, height) = drawn(&["#.", ".."]);
    let mended = bled_bytes(&pixels, width, height).expect("an edge to mend");
    for (column, row) in [(1, 0), (0, 1), (1, 1)] {
        assert_eq!(texel(&mended, width, column, row), GREEN_UNSEEN, "the texel at {column}, {row}");
    }
}

#[test]
fn the_colour_given_is_the_mean_of_the_texels_round_it() {
    let (pixels, width, height) = drawn(&["#.r"]);
    let mended = bled_bytes(&pixels, width, height).expect("an edge to mend");
    // Blue 30 and 10, green 200 and 20, red 20 and 220, each seen as much as the other.
    assert_eq!(texel(&mended, width, 1, 0), [20, 110, 120, 0]);
}

#[test]
fn each_texel_counts_as_much_as_it_is_seen_so_a_nearly_see_through_one_hardly_changes_the_colour() {
    let (pixels, width, height) = drawn(&["f.#"]);
    let mended = bled_bytes(&pixels, width, height).expect("an edge to mend");
    // The red is seen by 5 and the green by 255: blue (10 * 5 + 30 * 255) / 260, green (20 * 5 + 200 * 255) / 260, red (220 * 5 + 20 * 255) / 260, rounded.
    assert_eq!(texel(&mended, width, 1, 0), [30, 197, 24, 0]);
}

#[test]
fn a_texel_that_is_seen_only_a_little_is_still_where_the_colour_comes_from() {
    let (pixels, width, height) = drawn(&["f."]);
    let mended = bled_bytes(&pixels, width, height).expect("an edge to mend");
    assert_eq!(texel(&mended, width, 1, 0), [RED[0], RED[1], RED[2], 0]);
}

#[test]
fn what_is_seen_is_never_changed_and_no_texel_is_made_to_be_seen() {
    let (pixels, width, height) = drawn(&["..#..", ".#r#.", "..#..", "....f"]);
    let mended = bled_bytes(&pixels, width, height).expect("an edge to mend");
    assert_eq!(mended.len(), pixels.len());
    for (before, after) in pixels.as_chunks::<4>().0.iter().zip(mended.as_chunks::<4>().0) {
        assert_eq!(before[3], after[3], "the alpha of a texel is what it was");
        if before[3] != 0 {
            assert_eq!(before, after, "a texel that is seen is what it was");
        }
    }
}

#[test]
fn a_picture_with_no_edge_to_mend_is_left_as_it_is() {
    for rows in [&["####", "####"][..], &["....", "...."][..]] {
        let (pixels, width, height) = drawn(rows);
        assert_eq!(bled_bytes(&pixels, width, height), None, "{rows:?}");
    }
    assert_eq!(bled_bytes(&[], 0, 0), None, "nothing at all");
    assert_eq!(bled_bytes(&[0, 0, 0, 0], 2, 1), None, "pixels that are not as many as the size says");
}

/// A picture of one frame that lasts `ms` thousandths of a second, drawn as text.
fn image_of(rows: &[&str], ms: u32) -> RenderImage {
    let (pixels, width, height) = drawn(rows);
    let buffer = RgbaImage::from_raw(width as u32, height as u32, pixels).expect("pixels of that size");
    RenderImage::new(vec![Frame::from_parts(buffer, 0, 0, image::Delay::from_numer_denom_ms(ms, 1))])
}

#[test]
fn the_mended_picture_is_a_picture_of_its_own_with_the_size_and_the_delay_of_the_first() {
    let image = image_of(&["#.", ".."], 40);
    let mended = bled(&image).expect("an edge to mend");
    assert_eq!(mended.frame_count(), 1);
    assert_eq!(mended.size(0), image.size(0));
    assert_eq!(mended.delay(0).numer_denom_ms(), (40, 1));
    assert_ne!(mended.id, image.id, "a texture of its own, so that the picture that was decoded is not touched");
    assert_eq!(texel(mended.as_bytes(0).expect("a frame"), 2, 1, 1), GREEN_UNSEEN);
    assert_eq!(texel(image.as_bytes(0).expect("a frame"), 2, 1, 1), [0, 0, 0, 0], "the picture that was decoded is as it was");
}

#[test]
fn a_picture_that_is_all_seen_has_no_mended_copy() {
    assert!(bled(&image_of(&["##"], 40)).is_none());
}
