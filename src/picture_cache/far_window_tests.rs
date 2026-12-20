//! The pictures that a Thread has left behind are given back, and the ones that its last frame drew stay (`let_go_of_far`, `let_go_of_idle`). The windows here draw small pictures through `source`, as the
//! rows of a Thread do, and a view that says where its frame begins (`thread_framed`) is a Thread to the cache. What is given back is read in three places: the pictures that the cache holds, the
//! texture that each has in the window's atlas, and the decoded pixels, which are freed once nothing holds them.

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, div, img, px};

/// A view that draws the files it is told of through `source`, one under another, and where it is a Thread says where its frame begins before it does. A view that is not shown draws nothing and says
/// nothing, as a tab that is behind another does.
struct Reader {
    files: Vec<PathBuf>,
    thread: bool,
    shown: bool,
}

impl Render for Reader {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files: &[PathBuf] = if self.shown { &self.files } else { &[] };
        if self.shown && self.thread {
            thread_framed(cx.entity_id(), cx);
        }
        div().flex().flex_col().children(files.iter().map(|file| img(source(file.clone())).w(px(8.0)).h(px(8.0))))
    }
}

/// Two readers in one window, side by side: a Thread and what stands beside it, or two Threads.
struct Pair {
    first: Entity<Reader>,
    second: Entity<Reader>,
}

impl Render for Pair {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_row().child(self.first.clone()).child(self.second.clone())
    }
}

/// `count` small pictures in a folder of this test's own, each different from the others.
fn small_pictures(folder: &str, count: usize) -> Vec<PathBuf> {
    let dir = crate::testkit::scratch::fresh(folder);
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

/// A window with two readers that draw nothing yet; `threads` says which of them is a Thread.
fn window(cx: &mut TestAppContext, threads: (bool, bool)) -> (AnyWindowHandle, Entity<Reader>, Entity<Reader>) {
    let mut readers = None;
    let (handle, _pair) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
            let first = cx.new(|_| Reader { files: Vec::new(), thread: threads.0, shown: true });
            let second = cx.new(|_| Reader { files: Vec::new(), thread: threads.1, shown: true });
            readers = Some((first.clone(), second.clone()));
            cx.new(|_| Pair { first, second })
        })
        .expect("a window")
    });
    let (first, second) = readers.expect("both readers were made");
    (handle, first, second)
}

/// One screen: the first reader draws `a` and the second `b`, the pictures are read, and a second frame draws them.
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, (first, a): (&Entity<Reader>, &[PathBuf]), (second, b): (&Entity<Reader>, &[PathBuf])) {
    cx.update_window(handle, |_, window, cx| {
        first.update(cx, |reader, cx| {
            reader.files = a.to_vec();
            cx.notify();
        });
        second.update(cx, |reader, cx| {
            reader.files = b.to_vec();
            cx.notify();
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn held_files(cx: &mut TestAppContext) -> Vec<PathBuf> {
    cx.update(|cx| held_figures(cx).files)
}

fn decoded(cx: &mut TestAppContext, file: &Path) -> Arc<RenderImage> {
    cx.update(|cx| decoded_of(cx, file)).expect("the picture is held and read")
}

#[gpui_kit::test]
fn a_thread_gives_back_what_its_last_frame_left_out_and_keeps_what_it_drew(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("far-last-frame", 6);
    let (handle, thread, beside) = window(cx, (true, false));
    show(cx, handle, (&thread, &files[..4]), (&beside, &[]));
    let (left_0, left_1) = (decoded(cx, &files[0]), decoded(cx, &files[1]));
    let (kept_2, kept_3) = (decoded(cx, &files[2]), decoded(cx, &files[3]));
    cx.update_window(handle, |_, window, _| {
        assert!(window.has_image_atlas_entry(&left_0) && window.has_image_atlas_entry(&kept_2), "what a frame draws is in the atlas of the window");
    })
    .expect("the window is open");

    // The reader goes on: the next screen draws the last two of those and two more.
    crate::widgets::advance_clock(Duration::from_secs(5));
    show(cx, handle, (&thread, &files[2..]), (&beside, &[]));
    assert_eq!(held_files(cx).len(), 6, "all six are held until something gives them back: the first two are not drawn any more");

    let gone = cx.update(|cx| let_go_of_far(Some(thread.entity_id()), None, cx));
    assert_eq!(gone, 2, "the two that the last frame did not draw");
    let held = held_files(cx);
    assert!(files[2..].iter().all(|file| held.contains(file)) && held.len() == 4, "the four that it drew stay: {held:?}");
    cx.update_window(handle, |_, window, _| {
        assert!(!window.has_image_atlas_entry(&left_0) && !window.has_image_atlas_entry(&left_1), "the texture of each that went is given back");
        assert!(window.has_image_atlas_entry(&kept_2) && window.has_image_atlas_entry(&kept_3), "and the ones that stay keep theirs");
    })
    .expect("the window is open");
    assert_eq!((Arc::strong_count(&left_0), Arc::strong_count(&left_1)), (1, 1), "nothing but this test holds the decoded pixels of the ones that went");
    assert!(Arc::strong_count(&kept_2) > 1, "the cache still holds the decoded pixels of the ones that stay");

    // One that went is read again when it is drawn again, and is held again.
    crate::widgets::advance_clock(Duration::from_secs(5));
    show(cx, handle, (&thread, &files[..2]), (&beside, &[]));
    assert!(held_files(cx).contains(&files[0]) && cx.update(|cx| decoded_of(cx, &files[0])).is_some(), "it is read again");
}

#[gpui_kit::test]
fn a_thread_that_draws_no_new_frame_keeps_every_picture_it_shows_however_long_it_stands(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("far-at-rest", 4);
    let (handle, thread, beside) = window(cx, (true, false));
    show(cx, handle, (&thread, &files[..]), (&beside, &[]));
    // A window at rest draws nothing, and an hour goes by: what it shows is what its last frame drew, and a picture that was let go of would be read again at its next frame, in view.
    crate::widgets::advance_clock(Duration::from_secs(3600));
    assert_eq!(cx.update(|cx| let_go_of_far(Some(thread.entity_id()), None, cx)), 0, "every picture of the last frame is in view");
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 0, "and so for all the Threads");
    assert_eq!(held_files(cx).len(), 4);
}

#[gpui_kit::test]
fn a_picture_that_another_view_draws_in_the_frame_stays_though_the_thread_left_it_out(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("far-beside", 3);
    let (handle, thread, beside) = window(cx, (true, false));
    show(cx, handle, (&thread, &files[..2]), (&beside, &files[..1]));
    crate::widgets::advance_clock(Duration::from_secs(5));
    // The Thread has gone on to the third, and a view that is no Thread (a picture that was hovered, a viewer) still draws the first.
    show(cx, handle, (&thread, &files[2..]), (&beside, &files[..1]));
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 1, "the second is far from the Thread and drawn by no one");
    let held = held_files(cx);
    assert!(held.contains(&files[0]) && held.contains(&files[2]) && !held.contains(&files[1]), "the first is drawn by the other view and stays, the third is in view: {held:?}");
    // When that view stops drawing it, it is left behind too.
    crate::widgets::advance_clock(Duration::from_secs(5));
    show(cx, handle, (&thread, &files[2..]), (&beside, &[]));
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 1);
    assert_eq!(held_files(cx), vec![files[2].clone()]);
}

#[gpui_kit::test]
fn a_picture_that_two_threads_draw_is_held_while_either_of_them_shows_it_and_goes_when_both_have_left_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("far-two-threads", 3);
    let (handle, one, other) = window(cx, (true, true));
    show(cx, handle, (&one, &files[..2]), (&other, &files[..1]));
    crate::widgets::advance_clock(Duration::from_secs(5));
    // The first Thread goes on to the third, and the other Thread's frame still draws the first: of the pictures that the first drew alone, the second is left behind, and the first, which both drew, is not.
    show(cx, handle, (&one, &files[2..]), (&other, &files[..1]));
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 1, "only the second, which the first Thread alone drew");
    let held = held_files(cx);
    assert!(held.contains(&files[0]), "the first picture was drawn by both Threads: what one leaves behind the other may still show");
    assert!(!held.contains(&files[1]) && held.contains(&files[2]));
    // A picture that two Threads drew was once held for good, whichever of them left it behind, and this test had the other Thread draw none. It goes now, when the last Thread that draws it has gone past it.
    crate::widgets::advance_clock(Duration::from_secs(5));
    show(cx, handle, (&one, &files[2..]), (&other, &files[2..]));
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 1, "the first, which neither of them draws now");
    assert_eq!(held_files(cx), vec![files[2].clone()]);
}

#[gpui_kit::test]
fn the_pictures_of_a_thread_that_is_gone_are_held_under_the_bound_alone(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("far-gone", 3);
    let (handle, thread, beside) = window(cx, (true, false));
    show(cx, handle, (&thread, &files[..2]), (&beside, &[]));
    crate::widgets::advance_clock(Duration::from_secs(5));
    show(cx, handle, (&thread, &files[2..]), (&beside, &[]));
    cx.update(|cx| thread_closed(thread.entity_id(), cx));
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 0, "no frame of that Thread will say that they are far: the bound takes them in time");
    assert_eq!(held_files(cx).len(), 3);
}

#[gpui_kit::test]
fn a_view_that_says_nothing_of_its_frames_is_no_thread_and_its_pictures_stay_under_the_bound(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("far-no-thread", 4);
    let (handle, first, second) = window(cx, (false, false));
    show(cx, handle, (&first, &files[..2]), (&second, &[]));
    crate::widgets::advance_clock(Duration::from_secs(60));
    show(cx, handle, (&first, &files[2..]), (&second, &[]));
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 0);
    assert_eq!(held_files(cx).len(), 4);
}

#[gpui_kit::test]
fn the_systems_last_word_gives_back_every_picture_that_no_frame_drew_lately_that_no_thread_has_in_view(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("far-idle", 4);
    let (handle, first, second) = window(cx, (false, false));
    show(cx, handle, (&first, &files[..]), (&second, &[]));
    let (old_0, old_3) = (decoded(cx, &files[0]), decoded(cx, &files[3]));
    crate::widgets::advance_clock(Duration::from_secs(60));
    // Two of them are drawn again now, and are in view; the other two were drawn a minute ago.
    show(cx, handle, (&first, &files[2..]), (&second, &[]));
    let gone = cx.update_window(handle, |_, window, cx| let_go_of_idle(window, cx)).expect("the window is open");
    assert_eq!(gone, 2);
    assert_eq!(held_files(cx), vec![files[2].clone(), files[3].clone()], "what was drawn in the last moments stays");
    cx.update_window(handle, |_, window, _| assert!(!window.has_image_atlas_entry(&old_0) && window.has_image_atlas_entry(&old_3))).expect("the window is open");
    assert_eq!(Arc::strong_count(&old_0), 1);
    // The files are the files they were.
    for (n, file) in files.iter().enumerate() {
        assert!(std::fs::metadata(file).is_ok_and(|meta| meta.len() > 0), "the file of the picture {n} is where it was");
    }
}

#[gpui_kit::test]
fn the_systems_last_word_leaves_the_thread_that_drew_last_what_it_has_in_view_and_takes_the_rest(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("far-idle-threads", 4);
    let (handle, behind, front) = window(cx, (true, true));
    // One Thread drew two pictures, and a minute later the other, which is in front now, drew two more: a window at rest draws no frame, and what each last drew is on its screen.
    show(cx, handle, (&behind, &files[..2]), (&front, &[]));
    crate::widgets::advance_clock(Duration::from_secs(60));
    behind.update(cx, |reader, _| reader.shown = false);
    show(cx, handle, (&behind, &[]), (&front, &files[2..]));
    crate::widgets::advance_clock(Duration::from_secs(60));
    let gone = cx.update_window(handle, |_, window, cx| let_go_of_idle(window, cx)).expect("the window is open");
    assert_eq!(gone, 2, "the pictures that the Thread behind drew a minute before the other drew");
    assert_eq!(held_files(cx), vec![files[2].clone(), files[3].clone()], "and the Thread in front keeps what it drew last, though that was a minute ago");
}
