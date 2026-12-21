//! The scene that the tests of the rows under the address field (`suggest_tests.rs`) and of the menu (`menu_tests.rs`) stand in: a window of the test platform with a stand-in for the
//! system's web view, the file asking for native pages, the keyboard in the address field and some pages already seen.
use super::*;
use crate::browser::native::model::TabId;
use crate::browser::native::suggest::Row;
use crate::browser::native::{Go, Host};
use crate::config::BrowserView;
use crate::palette::Command;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::settle;
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Bounds, Keystroke, Pixels, TestAppContext};
use std::cell::RefCell;

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Rc<Went>);

const SHELL: PaneId = 7800;

/// What the stand-in was told: the addresses it was sent to, how it was told to go (`Go`), where the page's container was put (`None`: hidden), who it gave the keyboard to (`true`:
/// the page), what was run in the page, and the zooms it was told to take (in the order they came).
#[derive(Default)]
pub(super) struct Went {
    pub(super) to: RefCell<Vec<String>>,
    pub(super) moves: RefCell<Vec<Go>>,
    pub(super) placed: RefCell<Vec<Option<Bounds<Pixels>>>>,
    pub(super) keyboard: RefCell<Vec<bool>>,
    pub(super) scripts: RefCell<Vec<String>>,
    pub(super) zoomed: RefCell<Vec<f64>>,
}

struct StandIn(Rc<Went>);

impl Host for StandIn {
    fn place(&self, _window: &mut Window, bounds: Option<Bounds<Pixels>>) {
        self.0.placed.borrow_mut().push(bounds);
    }
    fn open(&self, _tab: TabId, _url: &str) -> Result<(), String> {
        Ok(())
    }
    fn select(&self, _tab: TabId) {}
    fn close(&self, _tab: TabId) {}
    fn go(&self, _tab: TabId, to: Go) {
        self.0.moves.borrow_mut().push(to.clone());
        if let Go::Url(url) = to {
            self.0.to.borrow_mut().push(url);
        }
    }
    fn zoom(&self, _tab: TabId, zoom: f64) {
        self.0.zoomed.borrow_mut().push(zoom);
    }
    fn find(&self, _tab: TabId, _text: &str, _backwards: bool) {}
    fn script(&self, _tab: TabId, source: &str) {
        self.0.scripts.borrow_mut().push(source.to_string());
    }
    fn inspect(&self, _tab: TabId) -> bool {
        false
    }
    fn focus(&self, on: bool) {
        self.0.keyboard.borrow_mut().push(on);
    }
    fn has_focus(&self) -> bool {
        false
    }
    fn clear_data(&self) {}
}

/// The stand-in as the pages of a window that a test makes for itself, with a tab of other panes than this scene's.
#[cfg(target_os = "macos")]
pub(super) fn stand_in(went: &Rc<Went>) -> Rc<dyn Host> {
    Rc::new(StandIn(went.clone()))
}

fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window with a Browser tab in front, the file asking for native pages, the stand-in as the pages, the keyboard in the address field, and these pages (address, title) already seen.
pub(super) fn with_pages_seen(cx: &mut TestAppContext, seen: &[(&str, &str)]) -> Scene {
    scene(cx, seen, None, None)
}

/// The same scene with no page seen and a `browser_zoom` that the file says (in percent), which the first tab opens at.
pub(super) fn with_zoom_setting(cx: &mut TestAppContext, percent: u32) -> Scene {
    scene(cx, &[], Some(percent), None)
}

/// The same scene for a window that comes up with the pages that its layout kept (`State::browser_pages`): they are put where the window holds pages for a web view that is not made yet, and the
/// stand-in is the web view that the first draw of the Browser makes.
pub(super) fn with_pages_restored(cx: &mut TestAppContext, saved: &crate::config::BrowserPages) -> Scene {
    scene(cx, &[], None, Some(saved))
}

fn scene(cx: &mut TestAppContext, seen: &[(&str, &str)], zoom: Option<u32>, restored: Option<&crate::config::BrowserPages>) -> Scene {
    let (guard, handle, ws) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.browser_view = Some(BrowserView::Native);
        if let Some(percent) = zoom {
            ws.config.browser_zoom = percent;
        }
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    // The browser is being reached, as in the first moments of a window that wants it: nothing looks for the person's browser or starts one.
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewBrowserTab, window, cx))).expect("the window is open");
    cx.run_until_parked();
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_pages_restored(restored)));
    let went = Rc::new(Went::default());
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                // A window that comes up with pages kept in its layout has a first draw of the Browser with no page of its own: the pages are the ones that the layout kept.
                if restored.is_some() {
                    ws.native_first_draw(Rc::new(StandIn(went.clone())), window, cx);
                } else {
                    ws.native_stand_in(Rc::new(StandIn(went.clone())), window, cx);
                }
                for (url, title) in seen {
                    ws.native_remember(url, title);
                }
                ws.browser_edit_address(window, cx);
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    (guard, handle, ws, went)
}

/// The words are typed into the address field, over what it held.
pub(super) fn type_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, text: &str) {
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let field = ws.browser.field.clone().expect("the address field is open");
                field.update(cx, |field, cx| {
                    field.select_all(window, cx);
                    field.type_text(text, window, cx);
                });
            })
        })
        .expect("the window is open");
    settle(cx, handle);
}

pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &'static str) {
    cx.dispatch_keystroke(handle, Keystroke::parse(key).expect("a key"));
    cx.run_until_parked();
    frame(cx, handle);
}

pub(super) fn rows_now(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(Vec<Row>, usize)> {
    cx.update(|cx| ws.read(cx).native_suggested())
}

pub(super) fn the_field_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> bool {
    handle.update(cx, |_, window, cx| ws.read(cx).browser.field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window))).expect("the window is open")
}

pub(super) const SEEN: [(&str, &str); 3] = [
    ("https://rust-lang.org/learn", "Learn Rust"),
    ("https://news.example/rust-release", "Rust release notes"),
    ("https://other.example/", "Another page"),
];
