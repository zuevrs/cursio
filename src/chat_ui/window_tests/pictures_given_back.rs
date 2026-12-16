//! The frames that a Thread draws give back the pictures that were drawn from bytes a while ago and are over the room (`picture_cache/bytes.rs`): a diagram or a picture in an answer is decoded and
//! held for as long as the window lives otherwise, whatever Thread it was drawn in and whether that Thread is still open.

use super::message_time::{live_thread_saying, pass};
use super::*;
use crate::picture_cache::{ROOM_OF_BYTES, noted, source_of_bytes, start_over};

/// A 1 x 1 picture of a colour of its own for each `n`.
fn picture(n: usize) -> Arc<gpui_kit::Image> {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(1, 1, image::Rgba([(n % 256) as u8, (n / 256) as u8, 7, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    Arc::new(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, png))
}

#[gpui_kit::test]
fn a_frame_of_a_thread_gives_back_the_pictures_drawn_long_ago_that_are_over_the_room(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    start_over();
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, "Here is the answer.");
    // More pictures than the room holds, drawn by some Thread of this window, and a minute ago.
    let more = ROOM_OF_BYTES.most + 10;
    for n in 0..more {
        source_of_bytes(&picture(n));
    }
    assert_eq!(noted().len(), more, "all of them are noted as drawn");
    pass(cx, handle, &view, 60_000);
    assert_eq!(noted().len(), ROOM_OF_BYTES.most, "the Thread that draws gives back what is over the room");
}

#[gpui_kit::test]
fn the_picture_of_an_answer_that_is_in_view_is_drawn_by_every_frame_and_so_is_never_given_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    start_over();
    let shown = picture(900);
    let words = format!("Here it is:\n\n![shot](data:image/png;base64,{})", crate::mcp::base64(&shown.bytes));
    let (_guard, handle, _terminal, view) = live_thread_saying(cx, &words);
    // More pictures than the room holds, drawn elsewhere before a minute goes by.
    let more = ROOM_OF_BYTES.most + 10;
    for n in 0..more {
        source_of_bytes(&picture(n));
    }
    pass(cx, handle, &view, 60_000);
    assert_eq!(noted().len(), ROOM_OF_BYTES.most, "the pictures over the room were given back");
    assert!(noted().contains(&shown.id), "the picture in view was drawn by the frames of the minute, so it is not one of them");
    assert!(cx.update(|cx| shown.is_asset_cached(cx)), "and GPUI still holds it");
}
