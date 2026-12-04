//! The pictures that a terminal's program sent (Kitty graphics, iTerm2 files) and that the window drew are in the window's atlas until they are let go of (`App::drop_image`). A picture that
//! left the store gave its texture back at once (`picture_cache::retire_tests`); a pane that is closed with pictures still in its store has to give back every one of them too, or each pane that
//! was closed with a picture on it would leave the picture on the graphics card for as long as the window lives.

use super::*;
use crate::picture_cache::RenderSlot;
use crate::term_images::PixelFormat;
use crate::theme::{Appearance, Theme};
use gpui_kit::{AppContext as _, Entity, RenderImage, TestAppContext};
use std::sync::Arc;

/// A pane that is not asked to start, with a server of its own inside the test.
fn a_pane(cx: &mut TestAppContext, id: u32) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::spawn(&session, id, None, None, 100, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// Sends `drawn` pictures that the window draws (each is decoded the first time, and so has a texture) and then `unseen` that it does not, to the store of the pane. The textures of the drawn ones.
fn send(cx: &mut TestAppContext, terminal: &Entity<Terminal>, drawn: u32, unseen: u32) -> Vec<Arc<RenderImage>> {
    cx.update(|cx| {
        let images = terminal.read(cx).images.clone();
        let mut store = images.lock().unwrap();
        let mut textures = Vec::new();
        for id in 1..=drawn + unseen {
            store.insert_image(Some(id), PixelFormat::Rgba, 4, 4, vec![200; 4 * 4 * 4]).expect("a picture of 4 x 4 is kept");
            if id <= drawn {
                textures.push(store.get(id).expect("in the store").render_image(cx).expect("the picture is decoded"));
            }
        }
        textures
    })
}

#[gpui_kit::test]
fn the_pictures_that_a_pane_drew_are_given_back_to_the_window_when_the_pane_is_closed(cx: &mut TestAppContext) {
    let (_session, terminal) = a_pane(cx, 71);
    let store = cx.update(|cx| terminal.read(cx).images.clone());
    let textures = send(cx, &terminal, 4, 1);
    assert!(textures.iter().all(|texture| Arc::strong_count(texture) >= 2), "the store holds the texture of each picture it drew");
    assert_eq!(store.lock().unwrap().len(), 5);
    // The pane is closed: the last handle to it goes.
    cx.update(|_| drop(terminal));
    cx.run_until_parked();
    assert_eq!(store.lock().unwrap().len(), 0, "no picture is kept for a pane that is gone");
    let counts: Vec<usize> = textures.iter().map(Arc::strong_count).collect();
    assert!(counts.iter().all(|&count| count == 1), "the textures were handed to the window to be let go of, and are not kept: {counts:?}");
}