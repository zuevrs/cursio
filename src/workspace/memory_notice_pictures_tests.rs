//! What the system's word that it is short of memory lets go of among the pictures that Threads draw (`Workspace::let_go_of_memory`, `picture_cache::let_go_of_far`, `let_go_of_idle`): at the first
//! word the pictures that a Thread's last frame left out, at the last the ones that no frame has drawn for a moment and that the Thread that drew last has not in view. The pictures are held by the
//! app and not by a window, so the window that is told is not the one that draws them: the two views here have windows of their own.

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::memory::pressure::Pressure;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, div, img, px};

/// A view that draws the files it is told of, one under another, and where it is a Thread says where its frame begins before it does.
struct Reader {
    files: Vec<PathBuf>,
    thread: bool,
}

impl Render for Reader {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.thread {
            crate::picture_cache::thread_framed(cx.entity_id(), cx);
        }
        div().flex().flex_col().children(self.files.iter().map(|file| img(crate::picture_cache::source(file.clone())).w(px(8.0)).h(px(8.0))))
    }
}

/// `count` small pictures in a folder of this test's own, each different from the others.
fn small_pictures(count: usize) -> Vec<PathBuf> {
    let dir = crate::testkit::scratch::fresh("memory-pictures");
    (0..count)
        .map(|n| {
            let path = dir.join(format!("shot-{n}.png"));
            image::RgbaImage::from_fn(48, 32, |x, y| image::Rgba([(x * 5) as u8, (y * 7) as u8, (n * 20) as u8, 255]))
                .save_with_format(&path, image::ImageFormat::Png)
                .expect("a picture is written");
            path
        })
        .collect()
}

/// A window of its own for a reader that draws nothing yet.
fn reader_window(cx: &mut TestAppContext, thread: bool) -> (AnyWindowHandle, Entity<Reader>) {
    cx.update(|cx| gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Reader { files: Vec::new(), thread })).expect("a window"))
}

/// The reader draws `files`, they are read, and it draws them again.
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, reader: &Entity<Reader>, files: &[PathBuf]) {
    cx.update_window(handle, |_, window, cx| {
        reader.update(cx, |reader, cx| {
            reader.files = files.to_vec();
            cx.notify();
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The system says it is at `level`, to the window.
fn told(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, level: Pressure) {
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.let_go_of_memory(level, window, cx))).expect("the window is open");
}

/// Which of `files` the cache holds.
fn held(cx: &mut TestAppContext, files: &[PathBuf]) -> Vec<bool> {
    cx.update(|cx| files.iter().map(|file| crate::picture_cache::holds(cx, file)).collect())
}

#[gpui_kit::test]
fn the_first_word_of_trouble_gives_back_what_a_threads_last_frame_left_out_and_the_last_word_what_no_frame_draws(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, |window, cx| quiet_workspace(window, cx));
    let files = small_pictures(5);
    let (thread_at, thread) = reader_window(cx, true);
    let (other_at, other) = reader_window(cx, false);
    // A Thread draws three pictures and, a minute later, only the last of them; a view that is no Thread drew the other two a minute ago and has not drawn since.
    show(cx, thread_at, &thread, &files[..3]);
    show(cx, other_at, &other, &files[3..]);
    crate::widgets::advance_clock(Duration::from_secs(60));
    show(cx, thread_at, &thread, &files[2..3]);
    assert_eq!(held(cx, &files), vec![true; 5], "all five are held until something gives them back");

    told(cx, handle, &ws, Pressure::Normal);
    assert_eq!(held(cx, &files), vec![true; 5], "a system with room asks nothing");

    told(cx, handle, &ws, Pressure::Warn);
    assert_eq!(held(cx, &files), vec![false, false, true, true, true], "the first word: the two that the Thread's last frame left out go; the one it drew and the two of the other view stay");

    told(cx, handle, &ws, Pressure::Critical);
    assert_eq!(held(cx, &files), vec![false, false, true, false, false], "the last word: what no frame has drawn for a moment goes, and what the Thread that drew last has in view stays");
    for (n, file) in files.iter().enumerate() {
        assert!(std::fs::metadata(file).is_ok_and(|meta| meta.len() > 0), "the file of the picture {n} is where it was");
    }
}
