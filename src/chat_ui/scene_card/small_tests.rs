//! What the card keeps of a picture, as logic: the size it is kept at, the edge that the shrinking does not darken, the pictures that are refused, and what the bound lets go. Nothing here is the look of a tile.

use super::*;
use crate::testkit::scratch::Scratch;

fn png(path: &Path, width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) {
    RgbaImage::from_fn(width, height, |x, y| image::Rgba(pixel(x, y))).save(path).expect("a picture is written");
}

fn key(path: &Path, lay: Lay, room: (u32, u32)) -> Key {
    Key { path: path.to_path_buf(), lay, width: room.0, height: room.1 }
}

#[test]
fn the_room_of_a_tile_is_its_size_on_the_screen_in_steps_and_a_box_that_is_no_size_is_one_step() {
    assert_eq!(room_in_pixels((99.2, 62.0), 1.0), (112, 64), "a tile on a screen of one pixel to a point");
    assert_eq!(room_in_pixels((99.2, 62.0), 2.0), (208, 128), "and on a retina screen: 198.4 and 124 pixels, rounded up to a step");
    assert_eq!(room_in_pixels((99.2, 62.0), 1.5), room_in_pixels((99.2, 62.0), 1.52), "scales that are within a step of each other are one size to read a picture at");
    for points in [(0.0, 62.0), (99.2, -1.0), (f32::NAN, 62.0), (f32::INFINITY, 62.0)] {
        let (width, height) = room_in_pixels(points, 2.0);
        assert!(width >= STEP && height >= STEP && width % STEP == 0 && height % STEP == 0, "{points:?} is a size of whole steps");
    }
    assert_eq!(room_in_pixels((1.0e30, 62.0), 2.0).0, 16_384, "a box beyond what a picture can be is held to it");
}

#[test]
fn a_cover_keeps_the_shape_of_the_picture_at_the_size_that_fills_the_room_and_never_a_larger_one() {
    assert_eq!(kept_size((1600, 1000), Lay::Cover, (208, 128)), (208, 130), "a big picture is shrunk until its shorter side fills the room's");
    assert_eq!(kept_size((160, 100), Lay::Cover, (208, 128)), (160, 100), "a picture that is smaller than the room is kept as it is: the screen draws it larger");
    assert_eq!(kept_size((400, 4000), Lay::Cover, (208, 128)), (208, 2080), "a tall picture is as wide as the room, and its height is what it has to be");
    assert_eq!(kept_size((4000, 400), Lay::Cover, (208, 128)), (1280, 128), "a wide one is as high as the room");
    assert_eq!(kept_size((0, 0), Lay::Cover, (0, 0)), (1, 1), "a size that is nought is one pixel, not a division by nothing");
}

#[test]
fn a_fill_is_kept_at_the_frames_size_side_by_side_and_never_larger_than_the_picture() {
    assert_eq!(kept_size((1600, 1000), Lay::Fill, (30, 20)), (30, 20));
    assert_eq!(kept_size((10, 1000), Lay::Fill, (30, 20)), (10, 20), "a side that is shorter than the frame's is not made longer");
    assert_eq!(kept_size((10, 10), Lay::Fill, (30, 20)), (10, 10));
}

#[test]
fn shrinking_does_not_darken_the_edge_of_a_cut_out_layer() {
    // The left half is see-through and black, as most files write it; the right half is white and seen. Whatever of the picture can be seen after it is shrunk is as white as before.
    let picture = RgbaImage::from_fn(40, 20, |x, _| image::Rgba(if x < 20 { [0, 0, 0, 0] } else { [255, 255, 255, 255] }));
    let small = shrunk(picture, (10, 5));
    assert_eq!((small.width(), small.height()), (10, 5));
    let mut edge = 0;
    for pixel in small.pixels() {
        let [red, green, blue, alpha] = pixel.0;
        if alpha > 0 {
            assert!(red >= 250 && green >= 250 && blue >= 250, "a texel that can be seen is white, not the black of what is beside it: {pixel:?}");
        }
        if alpha > 0 && alpha < 255 {
            edge += 1;
        }
    }
    assert!(small.get_pixel(0, 2).0[3] == 0 && small.get_pixel(9, 2).0[3] == 255, "the sides stay as they were");
    // The filter reaches a texel to either side of the cut, so the edge is two columns of the five rows at the most.
    assert!(edge <= 10, "the edge is two columns of texels at the most: {edge}");
}

#[test]
fn a_picture_that_is_the_size_it_is_kept_at_is_not_changed() {
    let picture = RgbaImage::from_fn(8, 4, |x, y| image::Rgba([x as u8 * 30, y as u8 * 60, 7, 200]));
    assert_eq!(shrunk(picture.clone(), (8, 4)), picture);
    assert_eq!(shrunk(picture.clone(), (0, 4)), picture, "a size that is nought leaves it");
}

#[test]
fn a_picture_is_read_shrunk_to_its_room_in_the_order_of_colours_of_the_graphics_card() {
    let folder = Scratch::new("scene-card-small-decode");
    let dir = folder.create();
    let big = dir.join("big.png");
    png(&big, 800, 500, |x, _| if x < 400 { [255, 0, 0, 255] } else { [0, 0, 255, 255] });
    let image = decode(&key(&big, Lay::Cover, (208, 128))).expect("a picture that can be read");
    let size = image.size(0);
    assert_eq!((size.width.0, size.height.0), (208, 130), "kept at the size that fills the room");
    let bytes = image.as_bytes(0).expect("its pixels");
    assert_eq!(bytes.len(), 208 * 130 * 4, "and nothing more of it is held");
    assert_eq!(&bytes[..4], &[0, 0, 255, 255], "red in the file is blue, green, red, alpha in what the card draws");
    assert_eq!(&bytes[(207 * 4)..(207 * 4 + 4)], &[255, 0, 0, 255], "and blue in the file is red there");
    let tiny = dir.join("tiny.png");
    png(&tiny, 40, 25, |_, _| [10, 20, 30, 255]);
    let kept = decode(&key(&tiny, Lay::Cover, (208, 128))).expect("a small picture");
    assert_eq!((kept.size(0).width.0, kept.size(0).height.0), (40, 25), "a picture smaller than its room is not made larger");
}

#[test]
fn a_part_is_kept_at_the_size_of_its_frame_and_a_cut_out_part_keeps_the_colour_beside_its_edge() {
    let folder = Scratch::new("scene-card-small-part");
    let dir = folder.create();
    let part = dir.join("part.png");
    // A white disc on a see-through black ground, 400 pixels across.
    png(&part, 400, 400, |x, y| {
        let (dx, dy) = (x as f32 - 200.0, y as f32 - 200.0);
        if dx * dx + dy * dy < 150.0 * 150.0 { [255, 255, 255, 255] } else { [0, 0, 0, 0] }
    });
    let image = decode(&key(&part, Lay::Fill, (32, 32))).expect("a part that can be read");
    assert_eq!((image.size(0).width.0, image.size(0).height.0), (32, 32), "a frame of 32 pixels holds 32");
    let bytes = image.as_bytes(0).expect("its pixels");
    // The disc is twelve texels across the half of it, so it begins at the fourth texel of the middle row, and the filter spreads it into the third. The texel beside that one is outside it: see-through, with the
    // colour of the disc beside it and not the black of the file's ground.
    let at = (16 * 32 + 2) * 4;
    let outside = &bytes[at..at + 4];
    assert_eq!(outside[3], 0, "it is still see-through");
    assert!(outside[..3].iter().all(|part| *part > 200), "and has the colour of what it is beside, not black: {outside:?}");
    assert_eq!(&bytes[..4], &[0, 0, 0, 0], "a texel that is far from any edge stays as it was");
}

#[test]
fn a_file_that_is_no_picture_or_is_not_there_or_says_it_has_more_pixels_than_a_scene_may_is_not_read() {
    let folder = Scratch::new("scene-card-small-refused");
    let dir = folder.create();
    assert!(decode(&key(&dir.join("none.png"), Lay::Cover, (208, 128))).is_none(), "a file that is not there");
    let text = dir.join("text.png");
    std::fs::write(&text, "not a picture at all").expect("a file");
    assert!(decode(&key(&text, Lay::Cover, (208, 128))).is_none(), "a file that is not a picture");
    // A plain picture of 2200 by 2000 pixels is a few kilobytes of file, and four megabytes of pixels more than a scene may hold in one layer.
    let wide = dir.join("wide.png");
    png(&wide, 2200, 2000, |_, _| [1, 2, 3, 255]);
    assert!(u64::from(2200u32) * 2000 > crate::plugin_proto::picture::MOST_PIXELS, "the picture is over the bound");
    assert!(decode(&key(&wide, Lay::Cover, (208, 128))).is_none(), "a picture whose head says more pixels than a layer may have is not decoded");
    let fine = dir.join("fine.png");
    png(&fine, 2000, 2000, |_, _| [1, 2, 3, 255]);
    assert!(decode(&key(&fine, Lay::Cover, (208, 128))).is_some(), "and one at the bound is");
}

const MIB: usize = 1 << 20;

fn room() -> Room {
    Room { soft: 10 * MIB, hard: 30 * MIB, recent: Duration::from_secs(2) }
}

#[test]
fn nothing_goes_while_the_whole_is_under_the_soft_bound() {
    let held = [(4 * MIB, Duration::from_secs(60)), (4 * MIB, Duration::from_secs(30)), (2 * MIB, Duration::from_secs(10))];
    assert_eq!(how_many_go(&held, room()), 0, "ten mebibytes is the bound, not over it");
    assert_eq!(how_many_go(&[], room()), 0);
}

#[test]
fn over_the_soft_bound_the_pictures_that_have_been_idle_go_oldest_first_until_it_is_met() {
    let held = [(6 * MIB, Duration::from_secs(60)), (4 * MIB, Duration::from_secs(30)), (4 * MIB, Duration::from_secs(10)), (2 * MIB, Duration::from_millis(100))];
    assert_eq!(how_many_go(&held, room()), 1, "16 MiB held and 10 allowed: the first goes, which is 6, and what is left is not over");
    let even = [(3 * MIB, Duration::from_secs(60)), (3 * MIB, Duration::from_secs(50)), (3 * MIB, Duration::from_secs(40)), (3 * MIB, Duration::from_secs(30)), (3 * MIB, Duration::from_secs(20))];
    assert_eq!(how_many_go(&even, room()), 2, "15 MiB held: two go, which is 9 left");
    let late = [(2 * MIB, Duration::from_secs(60)), (9 * MIB, Duration::from_millis(500)), (9 * MIB, Duration::from_millis(100))];
    assert_eq!(how_many_go(&late, room()), 1, "20 MiB held, and the only one that has been idle goes: the two that were drawn a moment ago stay though they are over the bound");
}

#[test]
fn over_the_soft_bound_the_pictures_of_the_last_moments_stay_whatever_they_weigh() {
    let held = [(8 * MIB, Duration::from_millis(900)), (8 * MIB, Duration::from_millis(500)), (8 * MIB, Duration::from_millis(10))];
    assert_eq!(how_many_go(&held, room()), 0, "twenty-four mebibytes of what is on the screen are kept: a picture that goes while it is drawn is read again in the next frame and never shown");
}

#[test]
fn over_the_hard_bound_even_the_pictures_of_the_last_moments_go_oldest_first() {
    let held = [(12 * MIB, Duration::from_millis(900)), (12 * MIB, Duration::from_millis(500)), (12 * MIB, Duration::from_millis(10))];
    assert_eq!(how_many_go(&held, room()), 1, "36 MiB is over the hard bound of 30: the one drawn longest ago goes, and the two that are left are under it");
    let heavy = [(40 * MIB, Duration::from_millis(900))];
    assert_eq!(how_many_go(&heavy, room()), 1, "a picture that is alone and over the hard bound goes");
}
