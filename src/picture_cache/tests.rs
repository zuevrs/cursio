//! How many of the pictures held go, as plain arithmetic (`how_many_go`): by their number, by their weight, never the last few and never
//! one drawn a moment ago. The window side, with real pictures drawn, is in `window_tests`. `night_unbounded_growth`.

use super::*;

const SECOND: Duration = Duration::from_secs(1);
const LONG_AGO: Duration = Duration::from_secs(60);

/// A small room, so that the numbers can be followed by hand: at most 4 pictures and 100 bytes, the last 2 kept, 2 seconds of grace.
const SMALL: Room = Room { most: 4, safe: 2, most_bytes: 100, recent: Duration::from_secs(2) };

/// `count` pictures of `bytes` each, all drawn a minute ago.
fn idle(count: usize, bytes: usize) -> Vec<(usize, Duration)> {
    vec![(bytes, LONG_AGO); count]
}

#[test]
fn a_room_that_is_not_over_either_bound_lets_nothing_go() {
    assert_eq!(how_many_go(&[], SMALL), 0, "nothing held, nothing to let go");
    assert_eq!(how_many_go(&idle(4, 25), SMALL), 0, "four pictures of 25 bytes are the room exactly");
}

#[test]
fn too_many_pictures_let_the_oldest_go_down_to_the_room() {
    assert_eq!(how_many_go(&idle(7, 1), SMALL), 3, "seven are held, four stay");
}

#[test]
fn too_many_bytes_let_the_oldest_go_until_the_rest_fits() {
    // 4 x 40 is 160 bytes: the first goes (120 left, still over), the second goes (80 left, within).
    assert_eq!(how_many_go(&idle(4, 40), SMALL), 2);
}

#[test]
fn the_last_ones_stay_whatever_they_weigh() {
    // Three of 90 bytes are 270, but the last two are the safe ones: only the first goes.
    assert_eq!(how_many_go(&idle(3, 90), SMALL), 1);
    // Two that weigh five times the room each stay: they are what is on the screen.
    assert_eq!(how_many_go(&idle(2, 500), SMALL), 0);
}

#[test]
fn a_picture_drawn_a_moment_ago_is_never_let_go() {
    // The last four were drawn a second ago, the first two a minute ago: of the six, two have to go, and two may.
    let mut held = idle(6, 10);
    held[2..].iter_mut().for_each(|picture| picture.1 = SECOND);
    assert_eq!(how_many_go(&held, SMALL), 2);
    // With one more of the recent ones, only the one idle picture may go, though five are left for a room of four.
    let mut held = idle(6, 10);
    held[1..].iter_mut().for_each(|picture| picture.1 = SECOND);
    assert_eq!(how_many_go(&held, SMALL), 1);
}

#[test]
fn a_window_with_more_in_view_than_the_room_is_kept_whole() {
    // Twenty pictures of a gigabyte, all drawn in this very frame: letting one go would only read it again at the next frame.
    let in_view = vec![(1usize << 30, Duration::ZERO); 20];
    assert_eq!(how_many_go(&in_view, SMALL), 0);
}

/// A Retina screenshot decoded: 2,880 x 1,800 points at 4 bytes a pixel.
const SCREENSHOT: usize = 2880 * 1800 * 4;

#[test]
fn a_week_of_screenshots_drawn_a_thousand_times_faster_never_holds_more_than_the_room() {
    // 140 screenshots in a heavy week; here a thousand times that, one every three seconds of the clock, as the pictures of a Thread are
    // looked at one after another. Before this cache every one of them stayed (2.9 GB for the week, 2.9 TB here).
    const DRAWN: usize = 150_000;
    let mut held: Vec<(usize, Duration)> = Vec::new();
    let (mut most_held, mut most_weight) = (0, 0);
    for _ in 0..DRAWN {
        for picture in &mut held {
            picture.1 += Duration::from_secs(3);
        }
        // What a screenshot weighs held: its pixels and the texture of them (`held_weight`), so that the bound is the memory that the pictures take.
        held.push((held_weight(SCREENSHOT), Duration::ZERO));
        let gone = how_many_go(&held, ROOM);
        held.drain(..gone);
        most_held = most_held.max(held.len());
        most_weight = most_weight.max(held.iter().map(|picture| picture.0).sum::<usize>());
    }
    assert!(most_held <= MOST, "{most_held} pictures were held at the most");
    // The last `SAFE` are never let go for their weight (what is on the screen has to stay loaded), so what is held is the bound, or those newest, whichever is more. With the texture
    // counted twelve Retina screenshots are 475 MiB, over the bound: they are the screenful, and the thirteenth is what the bound lets go.
    let screenful = SAFE * held_weight(SCREENSHOT);
    assert!(most_weight <= MOST_BYTES.max(screenful), "{most_weight} bytes were held at the most, over {}", MOST_BYTES.max(screenful));
    assert_eq!(held.len(), SAFE.max(MOST_BYTES / held_weight(SCREENSHOT)), "the screenful stays, and nothing else of that weight");
}

/// A picture of one megapixel decoded: 4 MB of pixels.
const PHOTO: usize = 1000 * 1000 * 4;

#[test]
fn a_week_of_pictures_of_a_few_megabytes_is_bound_by_their_pixels_and_their_textures_together() {
    // Pictures beyond the screenful are held up to the bound, and the bound is what the memory takes: pixels and texture, so 33 of these where it let 67 stay when it counted the
    // pixels alone (and held twice the 256 MiB that it said).
    const DRAWN: usize = 150_000;
    let mut held: Vec<(usize, Duration)> = Vec::new();
    let mut most_weight = 0;
    for _ in 0..DRAWN {
        for picture in &mut held {
            picture.1 += Duration::from_secs(3);
        }
        held.push((held_weight(PHOTO), Duration::ZERO));
        let gone = how_many_go(&held, ROOM);
        held.drain(..gone);
        most_weight = most_weight.max(held.iter().map(|picture| picture.0).sum::<usize>());
    }
    assert!(most_weight <= MOST_BYTES, "{most_weight} bytes were held at the most, over {MOST_BYTES}");
    assert_eq!(held.len(), MOST_BYTES / held_weight(PHOTO));
    assert_eq!(held.len(), 33, "of 8 MB each, texture counted, in 256 MiB");
}

#[test]
fn a_picture_weighs_its_pixels_and_the_texture_that_the_card_keeps_of_them() {
    // Mended to the new fact (the bound counts the texture): a picture of 3 x 2 pixels is 24 bytes of pixels, and drawing it makes a texture of 24 more that is given back only
    // with the picture, so it weighs 48; a GIF counts every frame the same way.
    let one = RenderImage::new(vec![Frame::new(RgbaImage::new(3, 2))]);
    assert_eq!(weight_of(&one), 48, "pixels and texture");
    let gif = RenderImage::new(vec![Frame::new(RgbaImage::new(3, 2)), Frame::new(RgbaImage::new(3, 2)), Frame::new(RgbaImage::new(3, 2))]);
    assert_eq!(weight_of(&gif), 3 * 48, "every frame of it");
}

#[test]
fn a_week_of_tiny_pictures_is_bound_by_their_number() {
    const DRAWN: usize = 150_000;
    let mut held: Vec<(usize, Duration)> = Vec::new();
    for _ in 0..DRAWN {
        for picture in &mut held {
            picture.1 += Duration::from_secs(3);
        }
        held.push((4096, Duration::ZERO));
        let gone = how_many_go(&held, ROOM);
        held.drain(..gone);
        assert!(held.len() <= MOST, "{} pictures are held", held.len());
    }
    assert_eq!(held.len(), MOST);
}
