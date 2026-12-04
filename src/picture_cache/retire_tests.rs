//! The pictures that a terminal's program sends (Kitty graphics, iTerm2 files) live in the pane's bounded store, and the window draws each
//! one into a texture that GPUI keeps until it is told to let go (`night_unbounded_growth`). An image that left the store (pushed out by
//! the next, replaced, deleted or cleared) has to give its texture back, or a program that sends a picture after picture (a viewer that
//! plays a video in the terminal, a file manager's previews) would fill the graphics card for as long as the window lives.

use super::{RenderSlot, RetiredTextures};
use crate::term_images::{DeleteTarget, ImageStore, MAX_IMAGES, PixelFormat};
use gpui_kit::TestAppContext;

/// A 4 x 4 picture of raw pixels, which the store turns into a PNG.
fn pixels() -> Vec<u8> {
    vec![200; 4 * 4 * 4]
}

fn send(store: &mut ImageStore, id: Option<u32>) -> u32 {
    store.insert_image(id, PixelFormat::Rgba, 4, 4, pixels()).expect("a picture of 4 x 4 is kept")
}

/// What the window does at a frame: draws the pictures that are in view (each is decoded the first time) and takes back the ones that left.
fn frame(store: &mut ImageStore, in_view: &[u32], cx: &gpui_kit::App) -> usize {
    for &id in in_view {
        assert!(store.get(id).expect("in the store").render_image(cx).is_some(), "the picture is decoded");
    }
    store.take_retired().len()
}

#[gpui_kit::test]
fn a_program_that_sends_picture_after_picture_gives_back_every_texture_as_the_store_lets_go(cx: &mut TestAppContext) {
    // A hundred times what the store holds, one picture at each frame, as a video is played in a terminal.
    const SENT: usize = MAX_IMAGES * 100;
    let mut store = ImageStore::new();
    let mut gave_back = 0;
    cx.update(|cx| {
        for _ in 0..SENT {
            let id = send(&mut store, None);
            gave_back += frame(&mut store, &[id], cx);
        }
    });
    assert_eq!(store.len(), MAX_IMAGES);
    assert_eq!(gave_back, SENT - MAX_IMAGES, "each picture that the store let go was drawn, and its texture came back once");
    assert!(store.take_retired().is_empty(), "and nothing is held for a second time");
}

#[test]
fn a_picture_that_was_never_drawn_has_no_texture_to_give_back() {
    let mut store = ImageStore::new();
    for _ in 0..MAX_IMAGES * 3 {
        send(&mut store, None);
    }
    assert!(store.take_retired().is_empty(), "a window that is not shown draws nothing, and so holds nothing to give back");
}

#[gpui_kit::test]
fn a_picture_that_is_replaced_deleted_or_cleared_gives_its_texture_back(cx: &mut TestAppContext) {
    let mut store = ImageStore::new();
    cx.update(|cx| {
        let ids: Vec<u32> = (1..=4).map(|id| send(&mut store, Some(id))).collect();
        assert_eq!(frame(&mut store, &ids, cx), 0, "nothing has left yet");
        // The same number again replaces the picture that was drawn.
        send(&mut store, Some(1));
        assert_eq!(store.take_retired().len(), 1, "the picture of 1 that was replaced");
        // One deleted by its number.
        store.delete(DeleteTarget::ById(2));
        assert_eq!(store.take_retired().len(), 1, "the picture of 2 that was deleted");
        // Everything cleared: the new picture of 1 was never drawn and has no texture; 3 and 4 were drawn.
        store.delete(DeleteTarget::All);
        assert_eq!(store.take_retired().len(), 2, "the pictures of 3 and 4");
        assert!(store.is_empty());
    });
}
