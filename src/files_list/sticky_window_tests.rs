//! The folders that stick to the top of the Files tree while its rows scroll (b5188), as a window draws them. The windows are GPUI's test platform: the list is scrolled by setting the offset of
//! its scroll handle, as a turn of the wheel does, and what is read is what the frame drew (the probe names of the rows) and what a press on a row said. The arithmetic of which rows stick has
//! its own tests in `sticky.rs`.

use super::*;
use crate::files::Entry;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, InputEvent as _, ScrollStrategy, TestAppContext};

/// The rows in a window of their own, with what was clicked kept for the test to read.
struct Host {
    state: Entity<TreeState>,
    clicks: Rc<RefCell<Vec<(PathBuf, Click)>>>,
}

impl gpui_kit::Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        let shown = Shown {
            theme: Theme::new(crate::theme::Appearance::Dark),
            root: PathBuf::from("/p"),
            listed: false,
            looks: Default::default(),
            chosen: Default::default(),
            focused: false,
            menu_open: false,
            clicked: Rc::new(move |path, click, _, _| clicks.borrow_mut().push((path.to_path_buf(), click))),
            menu: Rc::new(|_, _, _, _, _| {}),
            width: 0.0,
            icons: crate::config::FileIcons::Calm,
            moving: None,
        };
        view(&self.state, shown, window, cx)
    }
}

fn item(path: &str, depth: usize, dir: bool, open: bool) -> Row {
    let name = path.rsplit('/').next().unwrap().to_string();
    Row::Item { entry: Entry { path: PathBuf::from(path), name, dir, link: false, target: None, ignored: false }, depth, open }
}

/// `src` with sixty files in it, then `tail.rs`, then `zeta` with forty: long enough to scroll far down inside `src`, and to leave it behind.
fn project() -> Vec<Row> {
    let mut rows = vec![item("/p/src", 0, true, true)];
    rows.extend((0..60).map(|n| item(&format!("/p/src/f{n:02}.rs"), 1, false, false)));
    rows.push(item("/p/tail.rs", 0, false, false));
    rows.push(item("/p/zeta", 0, true, true));
    rows.extend((0..40).map(|n| item(&format!("/p/zeta/g{n:02}.rs"), 1, false, false)));
    rows
}

struct Scene {
    handle: AnyWindowHandle,
    state: Entity<TreeState>,
    clicks: Rc<RefCell<Vec<(PathBuf, Click)>>>,
}

/// The window, 260 points wide and 260 tall, with the rows of `project` and a first frame drawn.
fn scene(cx: &mut TestAppContext) -> Scene {
    let state = cx.new(|cx| TreeState::new(cx));
    state.update(cx, |state, cx| state.set_items(items(&project(), Path::new("/p")), cx));
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let (handle, _host) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
            let (state, clicks) = (state.clone(), clicks.clone());
            cx.new(|_| Host { state, clicks })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(260.0), px(260.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    Scene { handle, state, clicks }
}

/// How far the list is scrolled, in real points: as the wheel does it, the offset goes negative.
fn scroll_to(cx: &mut TestAppContext, scene: &Scene, top: f32) {
    scene.state.read_with(cx, |state, _| state.scroll_handle().0.borrow().base_handle.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-top))));
}

/// Where the middle of a named row is after the frame is drawn again, if it is drawn at all.
fn centre_of(cx: &mut TestAppContext, scene: &Scene, name: &str) -> Option<(f32, f32)> {
    cx.update_window(scene.handle, |_, window, cx| {
        for _ in 0..3 {
            crate::probe::forget_named("files-sticky-");
            crate::probe::forget_named("file-");
            window.render_frame(cx);
        }
    })
    .unwrap();
    crate::probe::centre(name)
}

/// A press of the left button over a point of the window, as the mouse makes it, and then the button let go: each is its own turn of the app, as the tests of the rows do them.
fn click_at(cx: &mut TestAppContext, scene: &Scene, at: (f32, f32)) {
    let position = gpui_kit::point(gpui_kit::px(at.0), gpui_kit::px(at.1));
    cx.update_window(scene.handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
    })
    .unwrap();
    cx.update_window(scene.handle, |_, window, cx| {
        window.dispatch_event(gpui_kit::MouseUpEvent { button: MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }.to_platform_input(), cx);
    })
    .unwrap();
}

fn pitch() -> f32 {
    f32::from(px(row_height()))
}

#[gpui_kit::test]
fn nothing_sticks_at_the_top_and_a_folder_sticks_once_its_first_row_has_scrolled_away(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let scene = scene(cx);
    assert_eq!(centre_of(cx, &scene, "files-sticky-src"), None, "the list is at its top: nothing has scrolled out of sight");
    // Five rows and a little more down: `src` is above the top, and its files go on under it.
    scroll_to(cx, &scene, 5.0 * pitch() + 3.0);
    let at = centre_of(cx, &scene, "files-sticky-src").expect("src sticks to the top of the list");
    assert!(at.1 > 0.0 && at.1 < pitch(), "its row is the first row of the list: {at:?}");
    // The folder that is not above the top does not stick: `zeta` is far down.
    assert_eq!(centre_of(cx, &scene, "files-sticky-zeta"), None);
}

#[gpui_kit::test]
fn a_press_of_the_row_that_sticks_shuts_the_folder_and_is_not_heard_by_the_row_under_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let scene = scene(cx);
    scroll_to(cx, &scene, 12.0 * pitch() + 3.0);
    let at = centre_of(cx, &scene, "files-sticky-src").expect("src sticks to the top of the list");
    click_at(cx, &scene, at);
    assert_eq!(*scene.clicks.borrow(), [(PathBuf::from("/p/src"), Click::Fold)], "the press of the copy is a fold of the folder, and no file under it was read");
}

#[gpui_kit::test]
fn the_end_of_a_folder_pushes_its_row_up_out_of_the_top_as_the_list_goes_by(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let scene = scene(cx);
    // The last file of `src` is the sixtieth row; the row of `src` is pushed up when that row is within a row of the top.
    scroll_to(cx, &scene, 60.0 * pitch() + 11.0);
    let at = centre_of(cx, &scene, "files-sticky-src").expect("src still sticks while its last file is in sight");
    assert!(at.1 < pitch() / 2.0 - 5.0, "the row has gone up by what the end of the folder has come into its way: {at:?}");
    // Past the folder, `src` is gone and the folder that the top row is in has taken its place.
    scroll_to(cx, &scene, 64.0 * pitch());
    assert_eq!(centre_of(cx, &scene, "files-sticky-src"), None);
    assert!(centre_of(cx, &scene, "files-sticky-zeta").is_some(), "zeta sticks where its files are at the top");
}

#[gpui_kit::test]
fn a_list_that_scrolls_itself_as_it_is_laid_out_asks_for_one_more_frame_and_then_shows_the_folders_that_stick(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let scene = scene(cx);
    let frames_asked_for = |cx: &mut TestAppContext| cx.update_window(scene.handle, |_, window, cx| window.simulate_next_frame(cx)).unwrap();
    frames_asked_for(cx);
    // A row asked for far down is taken by the list as it is laid out, after the folders that stick were worked out for the rows at its top.
    scene.state.update(cx, |state, _| state.scroll_to_item(30, ScrollStrategy::Top));
    cx.update_window(scene.handle, |_, window, cx| window.render_frame(cx)).unwrap();
    assert!(frames_asked_for(cx) > 0, "the copies were worked out for the old place of the list: one more frame is asked for");
    assert!(centre_of(cx, &scene, "files-sticky-src").is_some(), "src sticks above the row that was asked for");
}

#[gpui_kit::test]
fn a_row_walked_to_is_put_under_the_folders_that_stick_and_never_under_the_top_of_the_list(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let scene = scene(cx);
    scroll_to(cx, &scene, 20.0 * pitch());
    assert!(centre_of(cx, &scene, "files-sticky-src").is_some(), "src sticks above the rows at the top");
    let read = |cx: &mut TestAppContext| scene.state.read_with(cx, |state, _| reading(state.scroll_handle()));
    // Walking up to the tenth file: it is put one row under the top of the list, the row that `src` has. The list takes the scroll as it is laid out, in the frames that `centre_of` draws.
    scene.state.update(cx, |state, _| reveal_row(state, 10));
    let at = centre_of(cx, &scene, "file-src-f09-rs").expect("the row is drawn");
    let (top, _) = read(cx);
    assert!((top - 9.0 * pitch()).abs() < 0.5, "the row is one row under the top of the list: the list is {top} down");
    assert!(at.1 > pitch(), "the row is under the folder that sticks: {at:?}");
    // Walking down to a row that is under the foot of the list: it is put at the foot.
    scene.state.update(cx, |state, _| reveal_row(state, 50));
    centre_of(cx, &scene, "file-src-f49-rs");
    let (top, viewport) = read(cx);
    assert!((top - (51.0 * pitch() - viewport)).abs() < 0.5, "the row is the last one that shows: the list is {top} down in a window of {viewport}");
}
