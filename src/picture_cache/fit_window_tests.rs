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

/// A window that draws the files it is told of, each in the box, the way the Thread draws a thumbnail (`fitted`), or whole (`source`). A `thread` says where its frame begins before it draws, as the Thread does.
struct Drawn {
    files: Vec<PathBuf>,
    fitted: bool,
    thread: bool,
}

impl Render for Drawn {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.thread {
            thread_framed(cx.entity_id(), cx);
        }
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
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Drawn { files: Vec::new(), fitted, thread: false })).expect("a window")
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
fn a_picture_that_is_read_after_its_row_left_the_frame_is_shrunk_all_the_same(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (gone, shown) = (big_picture("picture-cache-unseen-gone"), big_picture("picture-cache-unseen-shown"));
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Drawn { files: Vec::new(), fitted: true, thread: false })).expect("a window")
    });
    let frame = |cx: &mut TestAppContext, files: Vec<PathBuf>| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.files = files;
                cx.notify();
            });
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    // One frame asks for the first picture, the next is of a list that has gone on and asks for the second, and only then does the background read the two files.
    frame(cx, vec![gone.clone()]);
    frame(cx, vec![shown.clone()]);
    cx.run_until_parked();
    let drawn_last = cx.update(|cx| cx.global::<Pictures>().held.iter().find(|held| held.path == gone).map(|held| held.drawn)).expect("the picture that was asked for is held");
    crate::widgets::advance_clock(Duration::from_secs(5));
    // The first is not drawn again. The second is, and every picture that is drawn is a look at the cache.
    for _ in 0..3 {
        frame(cx, vec![shown.clone()]);
        cx.run_until_parked();
    }
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        let held = pictures.held.iter().find(|held| held.path == gone).expect("the picture that was read is held");
        assert!(matches!(held.fitting, Fitting::Small(_)) && held.item.is_none(), "it is held at the size of its box, and the decoded picture of its file is let go");
        assert!(held.weight() * 2 < held_weight(400 * 300 * 4), "it holds {} bytes where its file's picture would hold {}", held.weight(), held_weight(400 * 300 * 4));
        assert_eq!(held.drawn, drawn_last, "no frame drew it, so it is the first to go when the bound is over, as it was");
    });
}

#[gpui_kit::test]
fn a_frame_of_a_thread_that_draws_no_picture_shrinks_what_was_read_after_its_row_left(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (first, second) = (big_picture("picture-cache-words-first"), big_picture("picture-cache-words-second"));
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Drawn { files: Vec::new(), fitted: true, thread: true })).expect("a window")
    });
    let frame = |cx: &mut TestAppContext, files: Vec<PathBuf>| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.files = files;
                cx.notify();
            });
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    // The Thread asks for a picture in one frame and another in the next, and the files are read after both rows have gone on.
    frame(cx, vec![first.clone()]);
    frame(cx, vec![second.clone()]);
    cx.run_until_parked();
    // The frame that the reading ends with is of rows of words: it draws no picture, so no picture asks the cache for anything.
    frame(cx, Vec::new());
    cx.run_until_parked();
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        assert_eq!(pictures.held.len(), 2, "both are held");
        for held in &pictures.held {
            assert!(matches!(held.fitting, Fitting::Small(_)) && held.item.is_none(), "{} is held at the size of its box, and the decoded picture of its file is let go", held.path.display());
        }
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
