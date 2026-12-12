//! The mark of a link in the Files tree, as the real row draws it (`row`, in a window of its own): a row that is a link has the mark of one, a small glyph that the scripted runs know as
//! `files-link-…`, and a row that is not has none; the mark stands on its row, after the name. What it looks like (its glyph, its ink, its size) is not pinned here: it is read by looking at it.

use super::*;
use crate::files::Entry;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, TestAppContext};

/// The rows in a window of their own, with the looks that the tree was given.
struct Host {
    state: Entity<TreeState>,
    looks: Looks,
}

impl gpui_kit::Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let shown = Shown {
            theme: Theme::new(crate::theme::Appearance::Dark),
            root: PathBuf::from("/p"),
            listed: false,
            looks: self.looks.clone(),
            chosen: Default::default(),
            focused: false,
            menu_open: false,
            clicked: Rc::new(|_, _, _, _| {}),
            menu: Rc::new(|_, _, _, _, _| {}),
            width: 260.0,
            icons: crate::config::FileIcons::Calm,
            moving: None,
        };
        view(&self.state, shown, window, cx)
    }
}

fn row_of(path: &str, dir: bool, link: bool) -> Row {
    let name = path.rsplit('/').next().unwrap().to_string();
    Row::Item { entry: Entry { path: PathBuf::from(path), name, dir, link, target: None, ignored: false }, depth: 0, open: false }
}

#[gpui_kit::test]
fn a_row_that_is_a_link_has_the_mark_of_one_on_its_row_and_a_row_that_is_not_has_none(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let rows = vec![row_of("/p/src", true, false), row_of("/p/docs", false, true), row_of("/p/a.rs", false, false)];
    let looks: Looks = Rc::new(RefCell::new(super::looks(&Files::far(PathBuf::from("/p")), &rows)));
    let state = cx.new(|cx| TreeState::new(cx));
    state.update(cx, |state, cx| state.set_items(items(&rows, Path::new("/p")), cx));
    let (handle, _host) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
            let (state, looks) = (state.clone(), looks.clone());
            cx.new(|_| Host { state, looks })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(260.0), px(200.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    // Drawn again until the rows are in the table of what was drawn (it is one for the whole process).
    let drawn = cx
        .update_window(handle, |_, window, cx| {
            for _ in 0..8 {
                crate::probe::forget_named("file");
                window.render_frame(cx);
                if crate::probe::drawn_of("files-link-docs").is_some() && crate::probe::drawn_of("file-a-rs").is_some() {
                    break;
                }
            }
            ["file-docs", "files-link-docs", "file-a-rs", "files-link-a-rs", "files-link-src"].map(crate::probe::drawn_of)
        })
        .unwrap();
    let [docs, docs_mark, a, a_mark, src_mark] = drawn;
    assert!(docs.is_some() && a.is_some(), "the rows are drawn");
    assert!(a_mark.is_none(), "a file that is no link has no mark of one");
    assert!(src_mark.is_none(), "nor has a folder");
    let (docs, mark) = (docs.unwrap(), docs_mark.expect("the row of a link has the mark of one"));
    // On its own row, inside it, and after the name: in the half of the row where what stands after a name is.
    assert!(mark.1 >= docs.1 - 0.5 && mark.1 + mark.3 <= docs.1 + docs.3 + 0.5, "the mark stands on its row: {mark:?} in {docs:?}");
    assert!(mark.0 + mark.2 <= docs.0 + docs.2 + 0.5, "and inside it: {mark:?} in {docs:?}");
    assert!(mark.0 > docs.0 + docs.2 / 2.0, "after the name: {mark:?} in {docs:?}");
}
