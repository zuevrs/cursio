//! A picture that is drawn in a small box is held at the size of the box and not at the size of its file (`source_fitted`): what that size is, which pictures are shrunk at all, and how many of them the room
//! holds against the same pictures held whole. What is counted is bytes and pictures, never time. The window side, where a picture is drawn and then shrunk in the background, is in `fit_window_tests`.

use super::*;

const LONG_AGO: Duration = Duration::from_secs(60);

/// A decoded picture of `width` by `height` pixels of one colour, as GPUI hands it to the window (blue, green, red, alpha).
fn decoded(width: u32, height: u32, bgra: [u8; 4]) -> RenderImage {
    RenderImage::new(vec![Frame::new(RgbaImage::from_pixel(width, height, image::Rgba(bgra)))])
}

#[test]
fn a_picture_is_held_at_the_size_that_covers_its_box_and_never_at_a_larger_one() {
    assert_eq!(fitted_size((1000, 500), (250, 125)), (250, 125), "a quarter of each side");
    assert_eq!(fitted_size((1000, 500), (250, 250)), (500, 250), "a box that is square takes the size at which the picture covers it: the shorter side is the box's");
    assert_eq!(fitted_size((100, 50), (640, 400)), (100, 50), "a picture that is smaller than its box is held as it is: the screen draws it larger");
    assert_eq!(fitted_size((0, 0), (0, 0)), (1, 1), "a size of nought is a pixel, not a division by nothing");
}

#[test]
fn the_room_of_a_box_is_its_points_at_the_screens_scale_in_whole_steps() {
    assert_eq!(room_pixels((314.3, 200.0), 2.0), (640, 400));
    assert_eq!(room_pixels((314.3, 200.0), 1.0), (320, 208));
    assert_eq!(room_pixels((f32::NAN, -3.0), 2.0), (FIT_STEP, FIT_STEP), "a box that is not a size is one step");
    assert_eq!(room_pixels((1.0e30, 10.0), 1.0).0, 16_384, "a box beyond what a picture can be is held to it");
}

#[test]
fn only_a_picture_that_loses_a_good_part_of_its_pixels_is_shrunk() {
    let big = decoded(1000, 500, [1, 2, 3, 255]);
    assert_eq!(shrunk_size(&big, (250, 125)), Some((250, 125)), "a sixteenth of the pixels is worth it");
    assert_eq!(shrunk_size(&decoded(1000, 500, [1, 2, 3, 255]), (900, 450)), None, "four fifths of the pixels stay: it is drawn from the whole");
    assert_eq!(shrunk_size(&decoded(100, 50, [1, 2, 3, 255]), (640, 400)), None, "a picture that is smaller than its box has nothing to give back");
    let animated = RenderImage::new(vec![Frame::new(RgbaImage::new(1000, 500)), Frame::new(RgbaImage::new(1000, 500))]);
    assert_eq!(shrunk_size(&animated, (250, 125)), None, "a picture of more frames than one is held whole");
}

#[test]
fn a_shrunk_picture_has_the_colour_and_the_alpha_of_the_picture_and_a_sixteenth_of_its_bytes() {
    let whole = decoded(400, 200, [10, 20, 30, 255]);
    let small = shrink(&whole, (100, 50)).expect("a picture shrinks");
    let (whole_bytes, small_bytes) = (whole.as_bytes(0).unwrap(), small.as_bytes(0).unwrap());
    assert_eq!((small.size(0).width.0, small.size(0).height.0), (100, 50));
    assert_eq!(small_bytes.len() * 16, whole_bytes.len(), "a sixteenth of the bytes");
    let near = |pixel: &[u8], want: [u8; 4], by: u8| pixel.iter().zip(want).all(|(got, want)| got.abs_diff(want) <= by);
    assert!(small_bytes.chunks(4).all(|pixel| near(pixel, [10, 20, 30, 255], 1)), "one colour stays that colour, with nothing seen through it");
    // Half see-through stays half see-through, and its colour is not darkened by the alpha.
    let faint = shrink(&decoded(400, 200, [200, 100, 50, 128]), (100, 50)).expect("a picture shrinks");
    for pixel in faint.as_bytes(0).unwrap().chunks(4) {
        assert!(near(pixel, [200, 100, 50, 128], 3), "{pixel:?}");
    }
}

#[test]
fn the_room_holds_more_than_twice_as_many_thumbnails_of_a_thread_when_they_are_held_at_the_size_they_show() {
    // The pictures of a long Thread of screenshots (1,100 by 700) drawn in thumbnails of 314 by 200 points on a screen that has two pixels to a point: all idle, as they are after a scroll.
    let whole = held_weight(1100 * 700 * 4);
    let (width, height) = fitted_size((1100, 700), room_pixels((314.3, 200.0), 2.0));
    let small = held_weight(width as usize * height as usize * 4);
    assert!(small * 2 < whole, "a thumbnail weighs {small} against {whole} bytes");
    let held_of = |each: usize| 400 - how_many_go(&vec![(each, LONG_AGO); 400], ROOM);
    let (before, after) = (held_of(whole), held_of(small));
    assert_eq!(before, MOST_BYTES / whole, "the bytes were the bound: {before} pictures");
    assert!(after > before * 2, "{after} pictures are held in the room where {before} were");
    assert!(after * small <= MOST_BYTES, "and they are within the bytes of the room");
}
