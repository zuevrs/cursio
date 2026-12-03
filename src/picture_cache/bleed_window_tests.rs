//! A layer of a scene is drawn from the picture with its edge mended, and any other picture of the same file from the picture as it was decoded, both held by the one cache (`bled`). The layer is a
//! picture of the plugin that `testkit::scene_plugin` writes: the hills of the pale scene, cut out of a see-through sky.

use super::*;
use crate::testkit::scene_plugin::{self, bgra_of};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Context, IntoElement, Render, TestAppContext, div};

/// A window that asks for the picture of one file twice in every frame, as a layer of a scene and as any picture, and keeps what it was given.
struct Asking {
    file: PathBuf,
    as_layer: Option<Picture>,
    as_picture: Option<Picture>,
}

impl Render for Asking {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.as_layer = Some(loaded_layer(&self.file, window, cx));
        self.as_picture = Some(picture_of(&self.file, false, window, cx));
        div()
    }
}

/// The picture of a frame as the window has it: ready, or the test fails.
fn ready(picture: &Option<Picture>, what: &str) -> Arc<RenderImage> {
    match picture {
        Some(Picture::Ready(image)) => image.clone(),
        _ => panic!("the picture {what} is not ready"),
    }
}

/// A texel of the file that cannot be seen and has one beside it that can: its column and row, and the colour that the texels beside it have, the mean as `bled_bytes` makes it.
fn edge_of(bytes: &[u8], width: usize, height: usize) -> (usize, usize) {
    (0..height)
        .flat_map(|row| (0..width).map(move |column| (column, row)))
        .find(|&(column, row)| {
            bytes[(row * width + column) * 4 + 3] == 0 && column + 1 < width && bytes[(row * width + column + 1) * 4 + 3] == 255
        })
        .expect("a texel of the hills that cannot be seen, with one beside it that can")
}

#[gpui_kit::test]
fn a_layer_is_drawn_from_the_picture_with_its_edge_mended_and_the_same_file_as_any_picture_is_drawn_as_it_was(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let fixture = scene_plugin::install("picture-cache-bleed");
    let file = fixture.file("pictures/pale-hills.png");
    let (bytes, width, height) = bgra_of(&file);
    let (column, row) = edge_of(&bytes, width, height);
    let at = (row * width + column) * 4;
    let seen_beside = (row * width + column + 1) * 4;

    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
            cx.new(|_| Asking { file: file.clone(), as_layer: None, as_picture: None })
        })
        .expect("a window")
    });
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        cx.run_until_parked();
    }
    let (layer, plain) = cx.update(|cx| {
        let asking = view.read(cx);
        (ready(&asking.as_layer, "as a layer"), ready(&asking.as_picture, "as any picture"))
    });

    let (layer_bytes, plain_bytes) = (layer.as_bytes(0).expect("a frame"), plain.as_bytes(0).expect("a frame"));
    assert_eq!(layer.size(0), plain.size(0), "the same size");
    assert_ne!(layer.id, plain.id, "the layer has a picture of its own, and the other is the one that was decoded");
    assert_eq!(&plain_bytes[at..at + 4], &[0, 0, 0, 0], "any picture is what the file says: see-through black");
    // The layer's texel is still see-through, and it has the colour of the texel that is seen beside it (the hills' colour there varies by the row, and the texel on the other side is see-through too).
    assert_eq!(layer_bytes[at + 3], 0, "the texel is still see-through");
    let seen = &plain_bytes[seen_beside..seen_beside + 3];
    for part in 0..3 {
        let given = i32::from(layer_bytes[at + part]);
        assert!((given - i32::from(seen[part])).abs() <= 40, "channel {part} of the texel is {given}, near the {} of the texel that is seen beside it", seen[part]);
        assert!(given > 100, "channel {part} of the texel is the colour of the hills, not black: {given}");
    }
    let changed = layer_bytes.iter().zip(plain_bytes).filter(|(a, b)| a != b).count();
    assert!(changed > 0 && changed < plain_bytes.len() / 2, "only the texels along the cut differ: {changed} of {} bytes", plain_bytes.len());
    for (mended, original) in layer_bytes.as_chunks::<4>().0.iter().zip(plain_bytes.as_chunks::<4>().0) {
        assert_eq!(mended[3], original[3], "no texel of the layer is more or less seen than the file says");
    }

    // One entry holds both, and it weighs both, so that the bound of the cache counts what is really held. Mended to the new fact: a picture weighs its pixels and the texture that the card
    // keeps of them (`held_weight`), so the two together weigh twice what their pixels do.
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        assert_eq!(pictures.held.len(), 1, "one file, one entry");
        assert_eq!(pictures.held[0].weight(), held_weight(plain_bytes.len() + layer_bytes.len()), "the picture and its mended copy, each with its texture");
    });
}

#[gpui_kit::test]
fn a_layer_with_no_edge_to_mend_is_drawn_from_the_picture_that_was_decoded(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let fixture = scene_plugin::install("picture-cache-bleed-sky");
    // The sky of the pale scene is seen all over: nothing is cut out of it.
    let file = fixture.file("pictures/pale-sky.png");
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
            cx.new(|_| Asking { file: file.clone(), as_layer: None, as_picture: None })
        })
        .expect("a window")
    });
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        cx.run_until_parked();
    }
    let (layer, plain) = cx.update(|cx| {
        let asking = view.read(cx);
        (ready(&asking.as_layer, "as a layer"), ready(&asking.as_picture, "as any picture"))
    });
    assert_eq!(layer.id, plain.id, "the same picture: no copy is made of what has nothing to mend");
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        // Mended to the new fact: the picture weighs its pixels and the texture of them (`held_weight`), once.
        assert_eq!(pictures.held[0].weight(), held_weight(plain.as_bytes(0).expect("a frame").len()), "and it weighs the picture once, with its texture");
    });
}
