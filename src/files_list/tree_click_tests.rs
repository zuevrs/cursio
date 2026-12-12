//! A row of the Files tree is the kit's `Tree` row: since kit 0.8 it is picked, and a folder opened or shut, when the press is let go over it (a click),
//! and not when it goes down (build110, t5). Cursio has no drag to start from a file row (the drags of the app are tabs, panes and an edge, none of
//! them from a row of a tree), so what a person feels is the later moment, and that a press carried off its row leaves it alone. Cursio's own
//! `clicked` of a row still runs once for a whole click, as it did.

use super::*;
use crate::files::Entry;
use gpui_kit::component::tree::TreeEvent;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, InputEvent as _, TestAppContext};

/// The rows in a window of their own, with what was clicked and what the tree said of its folders kept for the test to read.
struct Host {
    state: Entity<TreeState>,
    clicks: Rc<RefCell<Vec<PathBuf>>>,
    _told: gpui_kit::Subscription,
}

impl Host {
    fn new(state: Entity<TreeState>, clicks: Rc<RefCell<Vec<PathBuf>>>, folders: Rc<RefCell<Vec<String>>>, cx: &mut gpui_kit::Context<Self>) -> Self {
        let told = cx.subscribe(&state, move |_, _, event: &TreeEvent, _| match event {
            TreeEvent::Expanded(id) => folders.borrow_mut().push(format!("opened {id}")),
            TreeEvent::Collapsed(id) => folders.borrow_mut().push(format!("shut {id}")),
        });
        Host { state, clicks, _told: told }
    }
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
            clicked: Rc::new(move |path, _, _, _| clicks.borrow_mut().push(path.to_path_buf())),
            menu: Rc::new(|_, _, _, _, _| {}),
            width: 0.0,
            icons: crate::config::FileIcons::Calm,
            moving: None,
        };
        view(&self.state, shown, window, cx)
    }
}

fn row_of(path: &str, dir: bool) -> Row {
    let name = path.rsplit('/').next().unwrap().to_string();
    Row::Item { entry: Entry { path: PathBuf::from(path), name, dir, link: false, target: None, ignored: false }, depth: 0, open: false }
}

/// A press of the left button over a point of the window, as the mouse makes it. Each is its own turn of the app, so that what the tree says of its
/// folders (`TreeEvent`) has reached the host when the test reads it.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) {
    let position = gpui_kit::point(px(at.0), px(at.1));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }
                .to_platform_input(),
            cx,
        );
    })
    .unwrap();
}

/// The left button let go over a point of the window.
fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) {
    let position = gpui_kit::point(px(at.0), px(at.1));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseUpEvent { button: MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }.to_platform_input(),
            cx,
        );
    })
    .unwrap();
}

/// Where the middle of each of these rows is after a frame is drawn again (the table of what was drawn is one for the whole process: draw until the
/// rows are in it).
fn centres(cx: &mut TestAppContext, handle: AnyWindowHandle, names: &[&str]) -> Vec<(f32, f32)> {
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..8 {
            crate::probe::forget_named("file-");
            window.render_frame(cx);
            if names.iter().all(|name| crate::probe::centre(name).is_some()) {
                break;
            }
        }
        names.iter().map(|name| crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"))).collect()
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_row_is_picked_and_a_folder_opened_when_the_press_is_let_go_over_it_and_a_press_carried_off_its_row_leaves_both_alone(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let rows = vec![row_of("/p/src", true), row_of("/p/a.rs", false), row_of("/p/b.rs", false)];
    let state = cx.new(|cx| TreeState::new(cx));
    state.update(cx, |state, cx| state.set_items(items(&rows, Path::new("/p")), cx));
    let (clicks, folders) = (Rc::new(RefCell::new(Vec::new())), Rc::new(RefCell::new(Vec::new())));
    let (handle, _host) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
            let (state, clicks, folders) = (state.clone(), clicks.clone(), folders.clone());
            cx.new(|cx| Host::new(state, clicks, folders, cx))
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(260.0), px(200.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    let at = centres(cx, handle, &["file-src", "file-a-rs"]);
    let (src, a) = (at[0], at[1]);
    let selected = |cx: &mut TestAppContext| state.read_with(cx, |state, _| state.selected_index());
    // A press on a file: nothing is picked while it is down, and the file is picked when it is let go, and Cursio's own handler hears it once.
    press(cx, handle, a);
    assert_eq!(selected(cx), None, "the row is not picked by the press going down");
    assert!(clicks.borrow().is_empty(), "nor is it clicked");
    release(cx, handle, a);
    assert_eq!(selected(cx), Some(1), "it is picked when the press is let go over it");
    assert_eq!(*clicks.borrow(), [PathBuf::from("/p/a.rs")]);
    // A press on a folder: it opens on the release, not on the press.
    press(cx, handle, src);
    assert!(folders.borrow().is_empty(), "the folder is not opened by the press going down: {:?}", folders.borrow());
    release(cx, handle, src);
    assert_eq!(*folders.borrow(), ["opened /p/src"], "it is opened when the press is let go over it");
    // A press that goes down on one row and is let go over another leaves both rows alone.
    let at = centres(cx, handle, &["file-a-rs", "file-b-rs"]);
    let (a, b) = (at[0], at[1]);
    let before = (selected(cx), folders.borrow().len(), clicks.borrow().len());
    press(cx, handle, b);
    release(cx, handle, a);
    assert_eq!((selected(cx), folders.borrow().len(), clicks.borrow().len()), before, "a press carried off its row picks nothing");
}
