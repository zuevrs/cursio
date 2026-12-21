//! A picture shrunk from the pixels where they lie (`lean::shrunk_from`) is the very picture that a copy of it shrunk by `shrunk` is, and it holds a few rows beside the result and not a copy of the whole.

use super::*;
use crate::testkit::alloc::peak_of;
use super::lean::{Layout, shrunk_across, shrunk_from};

/// The pixels of a picture of `width` by `height`, blue, green, red and alpha, with every kind of pixel in it: see-through ones, half seen ones, opaque ones, bright ones and dark ones.
fn pixels(width: u32, height: u32, seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(12_345) | 1;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    (0..width * height)
        .flat_map(|_| {
            let draw = next();
            let alpha = match draw % 5 {
                0 => 0,
                1 => (draw >> 8) as u8,
                _ => 255,
            };
            [(draw >> 3) as u8, (draw >> 11) as u8, (draw >> 19) as u8, alpha]
        })
        .collect()
}

/// What the cache made of a picture before it was shrunk where it lies: a copy of the pixels, shrunk by `shrunk`.
fn from_a_copy(bgra: &[u8], size: (u32, u32), to: (u32, u32)) -> Vec<u8> {
    shrunk(RgbaImage::from_raw(size.0, size.1, bgra.to_vec()).expect("as many pixels as the size says"), to).into_raw()
}

#[test]
fn a_picture_is_shrunk_to_the_very_bytes_that_the_copy_of_it_was() {
    let cases = [
        ((7, 5), (3, 2)),
        ((64, 48), (20, 15)),
        ((33, 17), (33, 5)),
        ((17, 33), (5, 33)),
        ((100, 100), (99, 99)),
        ((1, 40), (1, 9)),
        ((40, 1), (9, 1)),
        ((2, 2), (1, 1)),
        ((300, 200), (31, 21)),
        ((128, 128), (64, 64)),
        // Made larger: the same sums, with a triangle one texel wide.
        ((5, 4), (9, 7)),
        ((3, 3), (3, 8)),
    ];
    for (n, (size, to)) in cases.into_iter().enumerate() {
        let bgra = pixels(size.0, size.1, n as u32);
        let lean = shrunk_from(&bgra, Layout::Bgra, size, to).expect("a size that is not nought");
        assert_eq!(lean.len(), to.0 as usize * to.1 as usize * 4, "{size:?} to {to:?}: four bytes for each texel");
        assert!(lean == from_a_copy(&bgra, size, to), "{size:?} to {to:?}: not the bytes that the copy of the picture made");
    }
}

#[test]
fn a_picture_of_any_layout_is_shrunk_to_the_bytes_of_the_same_picture_in_the_layout_that_gpui_keeps() {
    let (size, to) = ((90, 60), (23, 14));
    let bgra = pixels(size.0, size.1, 99);
    let rgba: Vec<u8> = bgra.chunks_exact(4).flat_map(|texel| [texel[2], texel[1], texel[0], texel[3]]).collect();
    let rgb: Vec<u8> = bgra.chunks_exact(4).flat_map(|texel| [texel[2], texel[1], texel[0]]).collect();
    let seen: Vec<u8> = bgra.chunks_exact(4).flat_map(|texel| [texel[0], texel[1], texel[2], 255]).collect();
    let want = shrunk_from(&bgra, Layout::Bgra, size, to).expect("shrinks");
    assert!(shrunk_from(&rgba, Layout::Rgba, size, to).expect("shrinks") == want, "red first, as the decoders make it");
    assert!(
        shrunk_from(&rgb, Layout::Rgb, size, to).expect("shrinks") == shrunk_from(&seen, Layout::Bgra, size, to).expect("shrinks"),
        "a picture that has no alpha is one that is seen all over"
    );
    // A picture that is the size already is not shrunk, only laid out as the result is.
    assert!(shrunk_from(&rgba, Layout::Rgba, size, size).expect("laid out") == bgra, "the same pixels, blue first");
    assert!(shrunk_from(&rgb, Layout::Rgb, size, size).expect("laid out") == seen, "and opaque");
}

#[test]
fn a_picture_that_several_threads_shrink_together_is_the_very_picture_that_one_thread_makes() {
    let cases = [
        ((7, 5), (3, 2)),
        ((64, 48), (20, 15)),
        ((33, 17), (33, 5)),
        ((1, 40), (1, 9)),
        ((40, 1), (9, 1)),
        ((300, 200), (31, 21)),
        ((640, 480), (192, 144)),
        // Made larger: the same sums, with a triangle one texel wide.
        ((5, 4), (9, 7)),
        ((3, 3), (3, 8)),
    ];
    for (n, (size, to)) in cases.into_iter().enumerate() {
        let bgra = pixels(size.0, size.1, n as u32 + 40);
        let one = shrunk_from(&bgra, Layout::Bgra, size, to).expect("a size that is not nought");
        // More threads than the result has rows are as many as it has.
        for stripes in [2, 3, 4, 7, 1000] {
            let several = shrunk_across(&bgra, Layout::Bgra, size, to, stripes).expect("a size that is not nought");
            assert!(several == one, "{size:?} to {to:?} by {stripes} threads: not the bytes that one thread made");
        }
    }
    // A picture that has no alpha is laid out in three bytes, and is made the same.
    let (size, to) = ((90, 60), (23, 14));
    let rgb: Vec<u8> = pixels(size.0, size.1, 3).chunks_exact(4).flat_map(|texel| [texel[2], texel[1], texel[0]]).collect();
    let one = shrunk_from(&rgb, Layout::Rgb, size, to).expect("shrinks");
    assert!(shrunk_across(&rgb, Layout::Rgb, size, to, 4).expect("shrinks") == one, "a picture that has no alpha, by four threads");
}

#[test]
fn a_picture_that_cannot_be_shrunk_says_so() {
    let bgra = pixels(8, 8, 1);
    assert!(shrunk_from(&bgra, Layout::Bgra, (8, 8), (0, 4)).is_none(), "a side that is nought");
    assert!(shrunk_from(&bgra, Layout::Bgra, (0, 8), (4, 4)).is_none());
    assert!(shrunk_from(&bgra, Layout::Bgra, (8, 9), (4, 4)).is_none(), "pixels that are not as many as the size says");
    assert!(shrunk_from(&bgra, Layout::Rgb, (8, 8), (4, 4)).is_none(), "nor in a layout that takes fewer bytes");
}

#[test]
fn what_is_see_through_all_over_is_nothing_and_what_is_half_seen_keeps_its_colour() {
    let clear = [200, 100, 50, 0].repeat(20 * 20);
    assert!(shrunk_from(&clear, Layout::Bgra, (20, 20), (5, 5)).expect("shrinks").iter().all(|byte| *byte == 0), "a texel that is see-through is black, so no dark colour is taken into a mean");
    let half = [10, 200, 90, 128].repeat(20 * 20);
    let kept = shrunk_from(&half, Layout::Bgra, (20, 20), (5, 5)).expect("shrinks");
    for texel in kept.chunks_exact(4) {
        assert_eq!(texel[3], 128, "as much of it can be seen as there was");
        for (colour, was) in texel[..3].iter().zip([10u8, 200, 90]) {
            assert!(colour.abs_diff(was) <= 2, "the colour of what can be seen: {colour} where it was {was}");
        }
    }
}

#[test]
fn a_picture_is_shrunk_with_a_few_rows_beside_the_result_and_not_a_copy_of_the_whole() {
    let (size, to) = ((800, 600), (200, 150));
    let bgra = pixels(size.0, size.1, 7);
    let whole = bgra.len();
    let (lean, peak) = peak_of(|| shrunk_from(&bgra, Layout::Bgra, size, to).expect("shrinks"));
    assert_eq!(lean.len(), 200 * 150 * 4);
    // The result is a fiftieth of the pixels, and a row is 3,200 bytes: the copy that was made before held all of the pixels again.
    assert!(peak < whole / 4, "{peak} bytes were held at the most where the pixels are {whole}");
}

/// The pixels of a picture of `width` by `height` that is seen whole all over (an alpha of 255 in every pixel), blue, green, red and alpha.
fn seen_whole(width: u32, height: u32, seed: u32) -> Vec<u8> {
    let mut bgra = pixels(width, height, seed);
    bgra.chunks_exact_mut(4).for_each(|texel| texel[3] = 255);
    bgra
}

/// A picture that is seen whole but at its edges, as the screenshot of a window with a shadow is: the first and the last pixels of a row are see-through or half seen, so that some runs of a row are seen whole and some are not.
fn seen_whole_but_at_its_edges(width: u32, height: u32, seed: u32) -> Vec<u8> {
    let mut bgra = seen_whole(width, height, seed);
    let width = width as usize;
    let rows = bgra.len() / (width * 4);
    for (row, line) in bgra.chunks_exact_mut(width * 4).enumerate() {
        let edge = if row < 3 || row + 3 >= rows { width } else { 21 };
        for (column, texel) in line.chunks_exact_mut(4).enumerate() {
            if column < edge || column + edge >= width {
                texel[3] = ((column * 29 + row * 7) as u8) % 200;
            }
        }
    }
    bgra
}

/// The picture `bgra` in each layout that it can be handed over in (red first, and without alpha where it has none), shrunk: the bytes of each are the bytes that the copy of the picture, shrunk by `shrunk`, is.
fn each_layout_is_shrunk_to_the_bytes_of_the_copy(bgra: &[u8], size: (u32, u32), to: (u32, u32), has_no_alpha: bool) {
    let want = from_a_copy(bgra, size, to);
    assert!(shrunk_from(bgra, Layout::Bgra, size, to).expect("shrinks") == want, "{size:?} to {to:?}: blue first");
    let rgba: Vec<u8> = bgra.chunks_exact(4).flat_map(|texel| [texel[2], texel[1], texel[0], texel[3]]).collect();
    assert!(shrunk_from(&rgba, Layout::Rgba, size, to).expect("shrinks") == want, "{size:?} to {to:?}: red first");
    if has_no_alpha {
        let rgb: Vec<u8> = bgra.chunks_exact(4).flat_map(|texel| [texel[2], texel[1], texel[0]]).collect();
        assert!(shrunk_from(&rgb, Layout::Rgb, size, to).expect("shrinks") == want, "{size:?} to {to:?}: no alpha");
    }
}

#[test]
fn a_picture_that_is_seen_whole_all_over_is_shrunk_to_the_very_bytes_that_the_copy_of_it_was() {
    // Rows that are and are not a whole number of the runs of pixels that are looked at together, shrunk and not.
    let cases = [((64, 40), (21, 13)), ((70, 41), (23, 14)), ((33, 17), (33, 5)), ((16, 16), (8, 8)), ((47, 9), (31, 9)), ((517, 29), (190, 11)), ((5, 4), (9, 7)), ((1000, 6), (333, 3)), ((19, 19), (19, 19))];
    for (n, (size, to)) in cases.into_iter().enumerate() {
        each_layout_is_shrunk_to_the_bytes_of_the_copy(&seen_whole(size.0, size.1, n as u32), size, to, true);
    }
}

#[test]
fn a_picture_that_is_see_through_at_its_edges_only_is_shrunk_to_the_very_bytes_that_the_copy_of_it_was() {
    let cases = [((100, 30), (31, 10)), ((75, 40), (75, 13)), ((131, 17), (40, 9)), ((64, 64), (16, 16)), ((200, 12), (99, 5))];
    for (n, (size, to)) in cases.into_iter().enumerate() {
        each_layout_is_shrunk_to_the_bytes_of_the_copy(&seen_whole_but_at_its_edges(size.0, size.1, n as u32), size, to, false);
    }
}
