//! A picture that a window draws in a small box (`source_fitted`) is held at the size of the box once the background has shrunk it, and the decoded picture of its file is let go; the same file drawn
//! whole is another entry that stays whole. What is counted is the bytes that the cache holds.

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, div, img, px};

/// The box that a picture is drawn in, in points.
const BOX: (f32, f32) = (100.0, 75.0);

/// A picture of 400 by 300 pixels, written to a folder that is this test's own: 480,000 bytes of pixels.
fn big_picture(folder: &str) -> PathBuf {
    let path = crate::testkit::scratch::fresh(folder).join("big.png");
    let mut png = Vec::new();
    RgbaImage::from_pixel(400, 300, image::Rgba([200, 30, 30, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    std::fs::write(&path, png).unwrap();
    path
}

/// A window that draws the files it is told of, each in the box, the way the Thread draws a thumbnail (`fitted`), or whole (`source`).
struct Drawn {
    files: Vec<PathBuf>,
    fitted: bool,
}

impl Render for Drawn {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let fitted = self.fitted;
        div().flex().flex_col().children(self.files.iter().map(move |file| {
            let source = if fitted { source_fitted(file.clone(), BOX) } else { source(file.clone()) };
            img(source).w(px(BOX.0)).h(px(BOX.1))
        }))
    }
}

/// Draws `files`, and draws again after each thing that the background does (the file is read, the picture is shrunk), as a window does by itself.
pub(super) fn draw(cx: &mut TestAppContext, files: Vec<PathBuf>, fitted: bool) {
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Drawn { files: Vec::new(), fitted })).expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.files = files;
            cx.notify();
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
}

#[gpui_kit::test]
fn a_picture_drawn_in_a_small_box_is_held_at_the_size_of_the_box_and_the_whole_of_its_file_is_let_go(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let path = big_picture("picture-cache-fitted");
    draw(cx, vec![path.clone()], true);
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        let [held] = pictures.held.as_slice() else { panic!("one file, one entry: {}", pictures.held.len()) };
        assert!(matches!(held.fitting, Fitting::Small(_)), "the background shrank it");
        assert!(held.item.is_none(), "and the decoded picture of the file is let go");
        let whole = held_weight(400 * 300 * 4);
        assert!(held.weight() * 2 < whole, "it holds {} bytes where the file's picture would hold {whole}", held.weight());
        assert!(matches!(held.decoded(), Some(Ok(_))), "and what is drawn from it is there");
    });
}

#[gpui_kit::test]
fn the_same_file_drawn_whole_is_held_whole_beside_the_copy_that_a_box_shows(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let path = big_picture("picture-cache-whole");
    draw(cx, vec![path.clone()], false);
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        let [held] = pictures.held.as_slice() else { panic!("one entry: {}", pictures.held.len()) };
        assert!(held.fit.is_none() && matches!(held.fitting, Fitting::Untouched), "a picture that is looked at whole is never shrunk");
        assert_eq!(held.weight(), held_weight(400 * 300 * 4), "it holds every pixel of its file, and its texture");
    });
}
