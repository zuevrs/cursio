//! The turned picture (`scene_turn::turn`): where a pixel goes, the colour at an edge, and what is refused.

use super::*;

/// A picture of `width` by `height` whose pixel `(x, y)` is `paint(x, y)` as (blue, green, red, alpha).
fn picture(width: usize, height: usize, paint: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            out.extend_from_slice(&paint(x, y));
        }
    }
    out
}

/// The pixel of a turned picture that lies at `(x, y)` of the plane.
fn at(turned: &Turned, x: i32, y: i32) -> [u8; 4] {
    let (column, row) = (x - turned.left, y - turned.top);
    if column < 0 || row < 0 || column as usize >= turned.width || row as usize >= turned.height {
        return [0; 4];
    }
    let at = (row as usize * turned.width + column as usize) * 4;
    [turned.bgra[at], turned.bgra[at + 1], turned.bgra[at + 2], turned.bgra[at + 3]]
}

fn quarter() -> Affine {
    // A quarter turn clockwise on a screen that counts down: (x, y) goes to (-y, x).
    Affine { a: 0.0, b: 1.0, c: -1.0, d: 0.0, e: 0.0, f: 0.0 }
}

#[test]
fn a_map_that_leaves_every_pixel_where_it_is_gives_back_the_picture_in_its_place() {
    let source = picture(5, 4, |x, y| [x as u8 * 40, y as u8 * 50, 7, 255]);
    let turned = turn(&source, 5, 4, Affine::IDENTITY, 1_000).expect("a picture");
    for y in 0..4 {
        for x in 0..5 {
            assert_eq!(at(&turned, x, y), [x as u8 * 40, y as u8 * 50, 7, 255], "pixel {x},{y}");
        }
    }
    assert_eq!(at(&turned, -1, 0)[3], 0, "the pixel beside the picture sees through");
    assert_eq!((turned.left, turned.top), (-1, -1), "a pixel to spare on every side");
    assert_eq!((turned.width, turned.height), (7, 6));
}

#[test]
fn a_quarter_turn_takes_each_pixel_to_where_a_quarter_turn_does() {
    // Two pixels across, one down: left red, right blue. A quarter turn clockwise stands them one above the other, red above blue, and the picture lies left of the origin.
    let source = picture(2, 1, |x, _| if x == 0 { [0, 0, 255, 255] } else { [255, 0, 0, 255] });
    let turned = turn(&source, 2, 1, quarter(), 1_000).expect("a picture");
    assert_eq!(at(&turned, -1, 0), [0, 0, 255, 255], "the first pixel is the top one");
    assert_eq!(at(&turned, -1, 1), [255, 0, 0, 255], "and the second the one under it");
    assert_eq!(at(&turned, 0, 0)[3], 0);
    assert_eq!(at(&turned, -2, 1)[3], 0);
}

#[test]
fn half_a_pixel_of_shift_is_half_of_each_neighbour() {
    let source = picture(2, 1, |x, _| if x == 0 { [0, 0, 200, 255] } else { [100, 0, 0, 255] });
    let shifted = Affine { e: 0.5, ..Affine::IDENTITY };
    let turned = turn(&source, 2, 1, shifted, 1_000).expect("a picture");
    let middle = at(&turned, 1, 0);
    assert!((i32::from(middle[0]) - 50).abs() <= 1 && (i32::from(middle[2]) - 100).abs() <= 1 && middle[3] == 255, "{middle:?}");
    let edge = at(&turned, 0, 0);
    assert!(edge[3] >= 127 && edge[3] <= 128 && edge[2] == 200, "the first pixel is half there and its colour is its own: {edge:?}");
}

#[test]
fn a_hard_edge_turned_has_no_dark_fringe_because_what_sees_through_counts_for_nothing_in_the_colour() {
    // A red square on a see-through black ground, turned by thirty degrees: every pixel that shows at all is red.
    let source = picture(12, 12, |x, y| if (3..9).contains(&x) && (3..9).contains(&y) { [0, 0, 255, 255] } else { [0, 0, 0, 0] });
    let (sin, cos) = (30.0f32.to_radians().sin(), 30.0f32.to_radians().cos());
    let turned = turn(&source, 12, 12, Affine { a: cos, b: sin, c: -sin, d: cos, e: 0.0, f: 0.0 }, 10_000).expect("a picture");
    let mut shown = 0;
    for pixel in turned.bgra.as_chunks::<4>().0 {
        if pixel[3] > 0 {
            shown += 1;
            assert!(pixel[0] <= 1 && pixel[1] <= 1 && pixel[2] >= 254, "an edge pixel of {} alpha is {pixel:?}", pixel[3]);
        }
    }
    assert!(shown > 30, "the square is there: {shown}");
}

#[test]
fn a_part_that_is_grown_comes_out_as_big_as_the_map_says() {
    let source = picture(4, 3, |_, _| [9, 9, 9, 255]);
    let turned = turn(&source, 4, 3, Affine { a: 3.0, d: 3.0, ..Affine::IDENTITY }, 10_000).expect("a picture");
    assert_eq!((turned.width, turned.height), (14, 11));
    assert_eq!(at(&turned, 6, 4), [9, 9, 9, 255]);
}

#[test]
fn what_is_not_a_picture_or_not_a_map_or_too_much_is_refused_and_does_not_panic() {
    let one = picture(1, 1, |_, _| [1, 2, 3, 255]);
    assert!(turn(&one, 1, 1, Affine::IDENTITY, 1_000).is_some(), "one pixel is a picture");
    assert_eq!(turn(&one, 0, 1, Affine::IDENTITY, 1_000), None, "no width");
    assert_eq!(turn(&one, 1, 0, Affine::IDENTITY, 1_000), None, "no height");
    assert_eq!(turn(&one, 2, 1, Affine::IDENTITY, 1_000), None, "pixels that are not all there");
    assert_eq!(turn(&[], 1, 1, Affine::IDENTITY, 1_000), None);
    assert_eq!(turn(&one, usize::MAX, usize::MAX, Affine::IDENTITY, 1_000), None, "a size that overflows");
    assert_eq!(turn(&one, MAX_SIDE + 1, 1, Affine::IDENTITY, usize::MAX), None, "a side longer than the decoder reads");
    for broken in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(turn(&one, 1, 1, Affine { a: broken, ..Affine::IDENTITY }, 1_000), None, "{broken}");
        assert_eq!(turn(&one, 1, 1, Affine { e: broken, ..Affine::IDENTITY }, 1_000), None, "{broken}");
    }
    assert_eq!(turn(&one, 1, 1, Affine { a: 0.0, d: 0.0, ..Affine::IDENTITY }, 1_000), None, "a growth of nothing flattens the picture");
    assert_eq!(turn(&one, 1, 1, Affine { a: 1.0, b: 1.0, c: 1.0, d: 1.0, e: 0.0, f: 0.0 }, 1_000), None, "so does a map with no inverse");
    assert_eq!(turn(&one, 1, 1, Affine { a: 1.0e7, d: 1.0e7, ..Affine::IDENTITY }, usize::MAX), None, "a growth that is huge");
    assert_eq!(turn(&one, 1, 1, Affine { e: 1.0e9, ..Affine::IDENTITY }, usize::MAX), None, "a place that is far away");
    let big = picture(100, 100, |_, _| [0, 0, 0, 255]);
    assert_eq!(turn(&big, 100, 100, Affine::IDENTITY, 100 * 100), None, "more pixels than the caller said it can afford (the pixel to spare counts)");
    assert!(turn(&big, 100, 100, Affine::IDENTITY, 102 * 102).is_some());
}

#[test]
fn a_picture_that_does_not_show_is_still_a_picture_of_nothing() {
    let source = picture(8, 8, |_, _| [5, 5, 5, 0]);
    let turned = turn(&source, 8, 8, quarter(), 10_000).expect("a picture");
    assert!(turned.bgra.iter().all(|byte| *byte == 0));
}

/// A decoded picture of `width` by `height` of one colour, as the window holds the pictures of a scene.
fn held(width: u32, height: u32) -> Arc<gpui_kit::RenderImage> {
    let buffer = image::RgbaImage::from_raw(width, height, picture(width as usize, height as usize, |x, y| [x as u8, y as u8, 9, 255])).expect("a buffer of the right size");
    Arc::new(gpui_kit::RenderImage::new(vec![image::Frame::new(buffer)]))
}

/// What a slot holds once the thread has left something in it; it fails after ten seconds, which only a thread that never answered takes.
fn left_in(slot: &Slot) -> Option<Turned> {
    let started = std::time::Instant::now();
    loop {
        if let Some(done) = slot.lock().expect("the slot").take() {
            return done;
        }
        assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(10)), "the thread never answered");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn a_picture_made_on_a_thread_is_the_picture_the_window_would_have_made_itself() {
    let source = held(23, 17);
    let map = Affine { a: 0.8, b: 0.6, c: -0.6, d: 0.8, e: 0.0, f: 0.0 };
    let slot = spawn(source.clone(), 23, 17, map, MOST_PIXELS).expect("a thread takes it");
    let there = left_in(&slot).expect("a picture");
    let here = turn(source.as_bytes(0).expect("pixels"), 23, 17, map, MOST_PIXELS).expect("a picture");
    assert_eq!(there, here);
}

#[test]
fn a_job_that_has_no_picture_to_work_from_or_no_map_to_work_by_leaves_nothing_and_the_threads_go_on() {
    // A picture with no frame, a map that flattens the picture, and a picture that would be too big: each leaves an answer of none, and the next job is still done.
    let empty = Arc::new(gpui_kit::RenderImage::new(Vec::<image::Frame>::new()));
    assert!(left_in(&spawn(empty, 8, 8, Affine::IDENTITY, MOST_PIXELS).expect("taken")).is_none());
    let flat = Affine { a: 1.0, b: 1.0, c: 1.0, d: 1.0, e: 0.0, f: 0.0 };
    assert!(left_in(&spawn(held(8, 8), 8, 8, flat, MOST_PIXELS).expect("taken")).is_none());
    assert!(left_in(&spawn(held(8, 8), 8, 8, Affine::IDENTITY, 10).expect("taken")).is_none(), "more pixels than the caller may afford");
    assert!(left_in(&spawn(held(8, 8), 8, 8, Affine::IDENTITY, MOST_PIXELS).expect("taken")).is_some());
}
