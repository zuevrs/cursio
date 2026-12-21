//! The pictures that are read in one step (`reads`): which of them begin and how many at once, and that what is read is the picture that the load of GPUI and the shrink after it made.

use super::reads::{FEWEST_READS, MOST_READS, MOST_STRIPES, READ_BUDGET, cost_of, helpers_free, helpers_wanted, may_begin, may_begin_with, most_reads, next_to_begin, read_cost, read_small, reads_for};
use super::*;
use image::{DynamicImage, ImageDecoder as _};

#[test]
fn the_first_read_begins_alone_whatever_it_costs_and_the_others_within_the_room_there_is() {
    assert!(may_begin(&[], READ_BUDGET * 4), "a picture that costs more than all the room runs alone");
    assert!(!may_begin(&[1], READ_BUDGET * 4), "and nothing runs beside it");
    assert!(may_begin(&[READ_BUDGET - 10], 10), "up to the room");
    assert!(!may_begin(&[READ_BUDGET - 10], 11), "and not past it");
    assert!(may_begin(&[1; MOST_READS][..most_reads() - 1], 1), "while there are fewer than the most");
    assert!(!may_begin(&[1; MOST_READS][..most_reads()], 1), "and no more at once than the most");
    assert!(may_begin_with(4, &[1; 3], 1) && !may_begin_with(4, &[1; 4], 1), "the most is the one that is given");
}

#[test]
fn a_machine_gives_the_reads_all_its_cores_but_two_within_a_fewest_and_a_most() {
    assert_eq!(reads_for(1), FEWEST_READS, "a machine with one core still runs the fewest");
    assert_eq!(reads_for(4), FEWEST_READS, "and one with four, which has only two to spare");
    assert_eq!(reads_for(6), 4, "two are the window's");
    assert_eq!(reads_for(8), MOST_READS, "eight cores run the most");
    assert_eq!(reads_for(64), MOST_READS, "and no machine runs more");
    assert!((FEWEST_READS..=MOST_READS).contains(&most_reads()), "this one: {}", most_reads());
}

#[test]
fn the_picture_that_was_drawn_last_begins_first_and_one_that_was_scrolled_past_never() {
    assert_eq!(next_to_begin(&[]), None);
    assert_eq!(next_to_begin(&[(true, true), (false, true), (true, true)]), Some(2), "of those that wait, the one drawn last");
    assert_eq!(next_to_begin(&[(true, true), (true, false)]), Some(0), "one that no frame draws any more is let be");
    assert_eq!(next_to_begin(&[(true, false), (false, true)]), None, "and one that does not wait is none to begin");
}

#[test]
fn the_threads_that_a_shrink_takes_beside_its_own_are_those_that_the_reads_leave_idle_and_never_more() {
    for most in 0..=8 {
        for busy in 0..=10 {
            for want in 0..=5 {
                let free = helpers_free(most, busy, want);
                assert!(free <= want, "{free} are given where {want} are wanted ({busy} at work of {most})");
                assert!(free == 0 || busy + free <= most, "{} threads at work where the reads may use {most}", busy + free);
                assert_eq!(free > 0, busy < most && want > 0, "some are given where one is idle and one is wanted ({busy} at work of {most}, {want} wanted)");
            }
        }
    }
    assert_eq!(helpers_free(6, 6, 3), 0, "where the reads are as many as they may be, each shrink is its own read's, as it was");
    assert_eq!(helpers_free(6, 1, 3), 3, "a read that runs alone has the others to take");
    let wanted = |side: u32| helpers_wanted((side, side));
    assert_eq!(wanted(64), 0, "a picture that is shrunk in no time has no help");
    assert!(wanted(2000) <= wanted(4000) && wanted(4000) <= wanted(8000), "a bigger picture wants no fewer");
    assert!(wanted(40_000) < MOST_STRIPES, "and one thread of the shrink is always the read's own");
}

#[test]
fn a_picture_that_is_drawn_in_a_box_is_read_in_one_step_whatever_its_size_and_one_that_is_drawn_whole_is_not() {
    assert_eq!(cost_of((2880, 1800)), 2880 * 1800 * 4, "what the pixels of the picture weigh");
    assert_eq!(read_cost(Some((2880, 1800)), Some((192, 192))), Some(cost_of((2880, 1800))));
    assert_eq!(read_cost(Some((100, 75)), Some((112, 80))), Some(cost_of((100, 75))), "a picture that is no more than its box is read as well: it is how many are decoded at once that is bounded");
    assert_eq!(read_cost(None, Some((192, 192))), None, "a kind of picture that is not read in one step");
    assert_eq!(read_cost(Some((2880, 1800)), None), None, "a picture that is drawn whole");
}

/// A picture of 160 by 120 with every kind of alpha in it: see-through on the left, half seen along the top, seen elsewhere.
fn picture() -> RgbaImage {
    RgbaImage::from_fn(160, 120, |x, y| {
        let alpha = if x < 20 {
            0
        } else if y < 30 {
            (x + y) as u8
        } else {
            255
        };
        image::Rgba([(x * 3) as u8, (y * 2) as u8, (x ^ y) as u8, alpha])
    })
}

fn png_of(picture: impl Into<DynamicImage>) -> Vec<u8> {
    let mut bytes = Vec::new();
    picture.into().write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).expect("a png");
    bytes
}

fn jpeg_of(picture: DynamicImage) -> Vec<u8> {
    let mut bytes = Vec::new();
    DynamicImage::ImageRgb8(picture.to_rgb8()).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Jpeg).expect("a jpeg");
    bytes
}

/// The bytes of a JPEG with the segment of an EXIF block that says `orientation` (1 to 8), put in after its start.
fn with_orientation(jpeg: &[u8], orientation: u8) -> Vec<u8> {
    let mut exif = b"Exif\0\0".to_vec();
    // A little endian block whose first directory is at 8, and in it one entry: the orientation, a short, one of it.
    exif.extend_from_slice(b"II*\0\x08\0\0\0");
    exif.extend_from_slice(&1u16.to_le_bytes());
    exif.extend_from_slice(&0x0112u16.to_le_bytes());
    exif.extend_from_slice(&3u16.to_le_bytes());
    exif.extend_from_slice(&1u32.to_le_bytes());
    exif.extend_from_slice(&[orientation, 0, 0, 0]);
    exif.extend_from_slice(&0u32.to_le_bytes());
    let mut out = jpeg[..2].to_vec();
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&exif);
    out.extend_from_slice(&jpeg[2..]);
    out
}

/// What GPUI makes of the bytes of a file: the orientation that the file says applied, and four bytes a pixel, blue first.
fn as_gpui_decodes(bytes: &[u8]) -> RenderImage {
    let format = image::guess_format(bytes).expect("a kind of picture");
    let mut decoder = image::ImageReader::with_format(std::io::Cursor::new(bytes), format).into_decoder().expect("a header");
    let orientation = decoder.orientation().expect("an orientation");
    let mut decoded = DynamicImage::from_decoder(decoder).expect("pixels");
    decoded.apply_orientation(orientation);
    let mut pixels = decoded.into_rgba8();
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    RenderImage::new(vec![Frame::new(pixels)])
}

/// The file at `path` (that has `bytes`) read in one step for a box of `room` pixels is the picture that GPUI's load of it made and the shrink of the cache made of that, on a copy.
fn assert_the_picture_that_the_load_and_the_shrink_made(path: &Path, bytes: &[u8], room: (u32, u32)) {
    let whole = as_gpui_decodes(bytes);
    let to = shrunk_size(&whole, room).expect("a picture that is worth shrinking");
    let before = shrink_by_copy(&whole, to).expect("the copy shrinks");
    let read = read_small(path, room).expect("a picture that is read in one step");
    assert_eq!(read.size(0), before.size(0), "the size that its box shows it at");
    assert!(read.as_bytes(0) == before.as_bytes(0), "the very pixels");
}

fn written(folder: &str, name: &str, bytes: &[u8]) -> PathBuf {
    let path = crate::testkit::scratch::fresh(folder).join(name);
    std::fs::write(&path, bytes).expect("a file is written");
    path
}

#[test]
fn a_png_that_is_read_in_one_step_is_the_picture_that_the_load_of_gpui_and_the_shrink_after_it_made() {
    let bytes = png_of(picture());
    let path = written("picture-cache-read-png", "big.png", &bytes);
    assert_the_picture_that_the_load_and_the_shrink_made(&path, &bytes, (48, 32));
    assert_the_picture_that_the_load_and_the_shrink_made(&path, &bytes, (80, 80));
}

#[test]
fn a_picture_of_another_colour_type_is_read_in_one_step_as_gpui_decodes_it() {
    let grey = png_of(image::GrayImage::from_fn(160, 120, |x, y| image::Luma([(x + y) as u8])));
    assert_the_picture_that_the_load_and_the_shrink_made(&written("picture-cache-read-grey", "grey.png", &grey), &grey, (48, 32));
    let opaque = png_of(DynamicImage::ImageRgba8(picture()).to_rgb8());
    assert_the_picture_that_the_load_and_the_shrink_made(&written("picture-cache-read-rgb", "rgb.png", &opaque), &opaque, (48, 32));
}

#[test]
fn a_jpeg_is_read_in_one_step_turned_as_the_file_says() {
    let jpeg = jpeg_of(DynamicImage::ImageRgba8(picture()));
    assert_the_picture_that_the_load_and_the_shrink_made(&written("picture-cache-read-jpeg", "photo.jpg", &jpeg), &jpeg, (48, 32));
    // A photograph that a phone took on its side says that it is to be turned a quarter (6): it is read in the shape that GPUI draws it in.
    let turned = with_orientation(&jpeg, 6);
    assert_the_picture_that_the_load_and_the_shrink_made(&written("picture-cache-read-turned", "turned.jpg", &turned), &turned, (32, 48));
}

#[test]
fn a_file_that_cannot_be_read_in_one_step_is_left_to_gpui() {
    let png = png_of(picture());
    let cut = written("picture-cache-read-cut", "cut.png", &png[..png.len() * 3 / 5]);
    assert!(read_small(&cut, (48, 32)).is_none(), "a file that stops short of its pixels says nothing of them here, and GPUI says what is the matter");
    let gif = written("picture-cache-read-other", "other.gif", b"GIF89a\x01\0\x01\0\0\0\0;");
    assert!(read_small(&gif, (1, 1)).is_none(), "a kind of picture that is not read in one step");
    assert!(read_small(&gif.with_file_name("missing.png"), (48, 32)).is_none(), "a file that is not there");
}

#[test]
fn a_picture_that_is_not_worth_shrinking_for_its_box_is_read_at_the_size_of_its_file_in_the_pixels_that_gpui_decodes() {
    let bytes = png_of(RgbaImage::from_pixel(40, 30, image::Rgba([1, 2, 3, 255])));
    let path = written("picture-cache-read-small", "small.png", &bytes);
    let read = read_small(&path, (48, 32)).expect("a picture is read whatever its box");
    let whole = as_gpui_decodes(&bytes);
    assert_eq!(read.size(0), whole.size(0), "at the size of its file");
    assert!(read.as_bytes(0) == whole.as_bytes(0), "in the very pixels that GPUI's load made");
    let opaque = png_of(DynamicImage::ImageRgba8(picture()).to_rgb8());
    let read = read_small(&written("picture-cache-read-rgb-whole", "rgb.png", &opaque), (400, 300)).expect("a picture is read whatever its box");
    assert!(read.as_bytes(0) == as_gpui_decodes(&opaque).as_bytes(0), "a picture that has no alpha is laid out as GPUI lays it out");
}
