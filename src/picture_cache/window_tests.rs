//! A window that draws the pictures of files through `source` holds at most `MOST` of them decoded, and one that draws them the way GPUI
//! does by itself holds every one it ever drew (`night_unbounded_growth`). The files here are the smallest picture there is, so that
//! what is counted is how many are held and not how much they weigh (the rule of the weights is pinned in `tests`).

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, div, img, px};

/// The smallest picture there is: a 1 x 1 PNG.
const TINY_PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
    0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
    0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// How many pictures a long stretch of use draws here, each once: four times what the room holds.
const DRAWN: usize = MOST * 4;

/// How many pictures of one screen are drawn together.
const SCREEN: usize = 4;

impl Pictures {
    fn len(&self) -> usize {
        self.held.len()
    }

    /// Whether the picture of `path` is held, read or not yet.
    fn holds(&self, path: &Path) -> bool {
        self.held.iter().any(|held| held.path == path)
    }

    /// Whether the picture of `path` is held and has been read.
    fn is_ready(&self, path: &Path) -> bool {
        self.held.iter().any(|held| held.path == path && matches!(held.item.get(), Some(Ok(_))))
    }
}

/// A window that draws the pictures of the files it is told of, one under another, as the field of a Thread or the preview of a file do:
/// through `source` where `held`, and the way GPUI keeps them by itself where not.
struct Shown {
    files: Vec<PathBuf>,
    held: bool,
}

impl Render for Shown {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let held = self.held;
        div().flex().flex_col().children(self.files.iter().map(move |file| {
            let source = if held { source(file.clone()) } else { ImageSource::from(file.clone()) };
            img(source).w(px(8.0)).h(px(8.0))
        }))
    }
}

/// `DRAWN` files of a folder that is this test's own, each a picture.
fn pictures(folder: &str) -> Vec<PathBuf> {
    let dir = crate::testkit::scratch::fresh(folder);
    (0..DRAWN)
        .map(|n| {
            let path = dir.join(format!("shot-{n}.png"));
            std::fs::write(&path, TINY_PNG).unwrap();
            path
        })
        .collect()
}

/// A window with nothing drawn yet.
fn window(cx: &mut TestAppContext, held: bool) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<Shown>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Shown { files: Vec::new(), held })).expect("a window")
    })
}

/// Draws `files` as one screen (the window draws them, they are read, the window draws them again), and lets a minute go by before
/// the next screen, as it does while a person reads.
fn look_at(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &gpui_kit::Entity<Shown>, files: &[PathBuf]) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.files = files.to_vec();
            cx.notify();
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    crate::widgets::advance_clock(Duration::from_secs(60));
}

/// How many of `files` GPUI holds in the table of its own (as it holds every picture that an `img` draws from a path).
fn kept_by_gpui(cx: &mut TestAppContext, files: &[PathBuf]) -> usize {
    cx.update(|cx| files.iter().filter(|file| cx.has_asset::<gpui_kit::ImgResourceLoader>(&Resource::from((*file).clone()))).count())
}

#[gpui_kit::test]
fn a_picture_that_gpui_draws_by_itself_is_held_for_good_so_the_window_never_gives_back_what_it_drew(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = pictures("picture-cache-plain");
    let (handle, view) = window(cx, false);
    for screen in files.chunks(SCREEN) {
        look_at(cx, handle, &view, screen);
    }
    // This is the growth: a Retina screenshot is 20 MB of it, and nothing in GPUI takes one out again.
    assert_eq!(kept_by_gpui(cx, &files), DRAWN, "every picture that was drawn is still held");
}

#[gpui_kit::test]
fn the_pictures_drawn_through_the_cache_are_held_at_the_room_and_none_is_left_in_gpuis_own_table(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = pictures("picture-cache-held");
    let (handle, view) = window(cx, true);
    let mut most = 0;
    for screen in files.chunks(SCREEN) {
        look_at(cx, handle, &view, screen);
        most = most.max(cx.update(|cx| cx.global::<Pictures>().len()));
    }
    assert!(most <= MOST, "{most} pictures were held at the most");
    assert_eq!(cx.update(|cx| cx.global::<Pictures>().len()), MOST, "a window that drew {DRAWN} pictures holds the {MOST} drawn last");
    assert_eq!(kept_by_gpui(cx, &files), 0, "the table of GPUI holds none of them: the cache does");
    // The ones held are the ones drawn last, and they are read: they are drawn at once the next time.
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        for file in &files[DRAWN - MOST..] {
            assert!(pictures.is_ready(file), "{} was drawn last and is held, read", file.display());
        }
        for file in &files[..DRAWN - MOST] {
            assert!(!pictures.holds(file), "{} was drawn long ago and is let go", file.display());
        }
    });
}

#[gpui_kit::test]
fn a_picture_that_was_let_go_is_read_again_when_it_is_drawn_again_and_one_drawn_twice_is_held_once(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = pictures("picture-cache-again");
    let (handle, view) = window(cx, true);
    for screen in files.chunks(SCREEN) {
        look_at(cx, handle, &view, screen);
    }
    let first = files[0].clone();
    assert!(!cx.update(|cx| cx.global::<Pictures>().holds(&first)), "the first picture was let go long ago");
    // Back again, twice in one frame: it is read, and it is held once, in the place of the one drawn longest ago.
    look_at(cx, handle, &view, &[first.clone(), first.clone()]);
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        assert!(pictures.is_ready(&first), "it was read again and is drawn");
        assert_eq!(pictures.len(), MOST, "the count stays at the room");
        assert_eq!(pictures.held.iter().filter(|held| held.path == first).count(), 1, "held once");
    });
}

#[gpui_kit::test]
fn the_pictures_of_one_screen_are_all_kept_though_they_are_more_than_the_room(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = pictures("picture-cache-screen");
    let (handle, view) = window(cx, true);
    // A screen of more pictures than the room has, drawn twice with no time between (as a window is drawn again and again at rest).
    let screen = &files[..MOST + 8];
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.files = screen.to_vec();
            cx.notify();
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        cx.run_until_parked();
    }
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        assert_eq!(pictures.len(), MOST + 8, "none of them is let go while it is in view");
        assert!(screen.iter().all(|file| pictures.is_ready(file)), "and all of them are read");
    });
}
