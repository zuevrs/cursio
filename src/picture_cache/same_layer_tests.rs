//! The mended copy of a layer (`bled`) is made once for the pictures that have the same pixels and are held together (b2966): the second scene whose layer is the very same picture under another
//! file name is drawn from the copy that the first made and pays nothing for it, a picture of other pixels has a copy of its own, and the memory of the copies keeps no pixels alive and no more
//! than a few entries (`MOST_MADE`). `bled` itself, and what it does to each texel, have their own tests (`bleed_tests`, `bleed_window_tests`).

use super::*;
use crate::testkit::scratch::Scratch;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Context, IntoElement, Render, TestAppContext, div};
use image::Rgba;

/// A picture of 8 by 8 texels, as the decoder hands it over: `colour` seen on the left half and see-through on the right, so that it has an edge to mend and a picture of another colour has other pixels.
fn half(colour: [u8; 3]) -> RgbaImage {
    RgbaImage::from_fn(8, 8, |column, _| if column < 4 { Rgba([colour[0], colour[1], colour[2], 255]) } else { Rgba([0, 0, 0, 0]) })
}

fn decoded(colour: [u8; 3]) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(vec![Frame::new(half(colour))]))
}

#[test]
fn the_copy_of_a_picture_is_made_once_for_every_picture_of_the_same_pixels_and_the_memory_of_copies_keeps_nothing_alive_and_stays_small() {
    let mut pictures = Pictures::default();
    let (one, same, other) = (decoded([200, 40, 30]), decoded([200, 40, 30]), decoded([30, 160, 60]));
    assert_ne!(one.id, same.id, "two pictures that were decoded apart");

    let first = pictures.mended_of(&one).expect("an edge to mend");
    let again = pictures.mended_of(&same).expect("the same pixels have the same edge");
    assert!(Arc::ptr_eq(&first, &again), "the second picture is given the copy that the first made");
    assert_ne!(first.id, one.id, "and it is a copy, not the picture that was decoded");
    let third = pictures.mended_of(&other).expect("an edge to mend");
    assert!(!Arc::ptr_eq(&first, &third) && third.as_bytes(0) != first.as_bytes(0), "other pixels have a copy of their own");

    // What the memory of copies knows is the copies that something still holds: once the cache has let them go, the next picture of those pixels makes its copy again.
    drop((first, again));
    let remade = pictures.mended_of(&one).expect("an edge to mend");
    assert_eq!(Arc::strong_count(&remade), 1, "the memory holds no copy itself, so a copy that was let go is gone");
    drop(third);

    // And it is a short list: the oldest entry goes when there are more than `MOST_MADE`.
    for blue in 0..=(2 * MOST_MADE) as u8 {
        let made = pictures.mended_of(&decoded([0, 0, blue])).expect("an edge to mend");
        assert!(pictures.made.len() <= MOST_MADE, "{} entries after {blue}", pictures.made.len());
        drop(made);
    }
}

#[test]
fn a_picture_with_nothing_to_mend_is_remembered_as_having_nothing_and_a_picture_with_other_pixels_is_not_mistaken_for_it() {
    let mut pictures = Pictures::default();
    let seen_all_over = |colour: [u8; 3]| Arc::new(RenderImage::new(vec![Frame::new(RgbaImage::from_fn(8, 8, |_, _| Rgba([colour[0], colour[1], colour[2], 255]))) ]));
    assert!(pictures.mended_of(&seen_all_over([10, 20, 30])).is_none(), "a sky that is seen all over has nothing to mend");
    assert!(pictures.mended_of(&seen_all_over([10, 20, 30])).is_none(), "and says so the second time too");
    assert!(pictures.mended_of(&decoded([10, 20, 30])).is_some(), "a picture with an edge is not taken for it");
}

/// A window that asks for each of its files as a layer of a scene in every frame and keeps what it was given.
struct AskingLayers {
    files: Vec<PathBuf>,
    given: Vec<Picture>,
}

impl Render for AskingLayers {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.given = self.files.iter().map(|file| loaded_layer(file, window, cx)).collect();
        div()
    }
}

#[gpui_kit::test]
fn a_second_scene_whose_layer_is_the_same_picture_under_another_name_is_drawn_from_the_copy_that_the_first_made(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let folder = Scratch::new("picture-cache-same-layer");
    folder.create();
    let (first, second, other) = (folder.join("hills.png"), folder.join("hills-again.png"), folder.join("meadow.png"));
    half([200, 40, 30]).save(&first).expect("a picture");
    half([200, 40, 30]).save(&second).expect("the same picture under another name");
    half([30, 160, 60]).save(&other).expect("a picture of other pixels");
    let files = vec![first.clone(), second, other];
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| AskingLayers { files: files.clone(), given: Vec::new() })).expect("a window")
    });
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        cx.run_until_parked();
    }
    let layers: Vec<Arc<RenderImage>> = cx.update(|cx| {
        view.read(cx).given.iter().map(|picture| match picture {
            Picture::Ready(image) => image.clone(),
            _ => panic!("a layer is not ready"),
        })
        .collect()
    });
    assert_eq!(layers.len(), 3);
    assert_eq!(layers[0].id, layers[1].id, "the same pixels under another name: one copy, made once");
    assert_ne!(layers[0].id, layers[2].id, "other pixels: a copy of their own");
    let decoded_first = cx.update(|cx| cx.global::<Pictures>().held.iter().find(|held| held.path == first).and_then(|held| held.item.get()).and_then(Result::ok).map(|image| image.id));
    assert_ne!(decoded_first, Some(layers[0].id), "and what is drawn is the mended copy, not the picture that was decoded");
}
