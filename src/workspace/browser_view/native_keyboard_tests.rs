//! Where the window's keyboard goes when a page of the Browser has it and then is not drawn any more (the fault of 2026-11-18: in a window that had shown a native page, letters
//! reached neither the Thread's field nor the Terminal, while Enter, the arrows and the window's chords still worked). Text is typed through GPUI's own view, which must be the
//! window's first responder for a letter to reach it; a chord is offered to every view of the window first and needs no first responder. A system view that has the keyboard and is
//! hidden, or taken out of the window, leaves it with the window itself, where a letter is heard by nothing. The system's view cannot be made here, so the host is a stand-in that
//! keeps the same rule: a page that is hidden or ended while it has the keyboard leaves it with nobody, unless the keyboard was given back first.
use super::*;
use crate::browser::native::model::TabId;
use crate::browser::native::{Go, Holder, Host};
use crate::testkit::browser::native::seam;
use crate::config::BrowserView;
use crate::palette::Command;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::settle;
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Bounds, Pixels, TestAppContext};
use std::cell::RefCell;

mod moves;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Rc<Seen>);

const SHELL: PaneId = 7800;

/// What the stand-in host went through.
#[derive(Default)]
struct Seen {
    /// The page has the keyboard: the first responder is a view inside the page's container.
    held: Cell<bool>,
    /// The keyboard fell to the window itself, which hears no letter: a view that had it was hidden or taken out while it did.
    lost: Cell<bool>,
    /// Every `focus(on)` that was asked, in order.
    asked: RefCell<Vec<bool>>,
    /// How many times the keyboard was given back to the window's own view.
    gave_back: Cell<u32>,
    /// Whether the page still had the keyboard when the host ended; nothing until it ends.
    ended_holding: Cell<Option<bool>>,
}

impl Seen {
    /// What the system does to the first responder that is hidden or taken out of the window: the window itself has it.
    fn hide_or_take_out(&self) {
        if self.held.replace(false) {
            self.lost.set(true);
        }
    }
}

struct StandIn(Rc<Seen>);

impl Host for StandIn {
    fn place(&self, _window: &mut Window, bounds: Option<Bounds<Pixels>>) {
        if bounds.is_none() {
            self.0.hide_or_take_out();
        }
    }
    fn open(&self, _tab: TabId, _url: &str) -> Result<(), String> {
        Ok(())
    }
    fn select(&self, _tab: TabId) {}
    fn close(&self, _tab: TabId) {}
    fn go(&self, _tab: TabId, _to: Go) {}
    fn zoom(&self, _tab: TabId, _zoom: f64) {}
    fn find(&self, _tab: TabId, _text: &str, _backwards: bool) {}
    fn script(&self, _tab: TabId, _source: &str) {}
    fn inspect(&self, _tab: TabId) -> bool {
        false
    }
    fn focus(&self, on: bool) {
        self.0.asked.borrow_mut().push(on);
        if on {
            self.0.held.set(true);
            self.0.lost.set(false);
        } else if self.0.held.replace(false) | self.0.lost.replace(false) {
            self.0.gave_back.set(self.0.gave_back.get() + 1);
        }
    }
    fn has_focus(&self) -> bool {
        self.0.held.get()
    }
    fn holder(&self) -> Holder {
        if self.0.held.get() {
            Holder::Page
        } else if self.0.lost.get() {
            Holder::Nobody
        } else {
            Holder::Window
        }
    }
    fn clear_data(&self) {}
}

impl Drop for StandIn {
    fn drop(&mut self) {
        // The system takes the page's views out of the window as the host ends: what had the keyboard in them loses it.
        self.0.ended_holding.set(Some(self.0.held.get()));
        self.0.hide_or_take_out();
    }
}

fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window with a Browser tab in front and a tab with a shell behind it, the file asking for native pages, the stand-in as the pages and a page that has the window's focus and,
/// by the frame that follows, the keyboard.
fn a_page_with_the_keyboard(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.browser_view = Some(BrowserView::Native);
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
    let seen = Rc::new(Seen::default());
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.native_stand_in(Rc::new(StandIn(seen.clone())), window, cx);
                // A press on the page gives it the window's focus.
                let focus = ws.browser.focus.clone();
                window.focus(&focus, cx);
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    assert!(cx.update(|cx| ws.read(cx).native_person()), "the pages are the stand-in's");
    assert!(seen.held.get(), "the frame gave the keyboard to the page that is drawn and has the window's focus: {:?}", seen.asked.borrow());
    (guard, handle, ws, seen)
}

/// The keyboard went back to the window's own view in the frame that followed `what`, and nobody lost it.
fn went_back_in_that_frame(cx: &mut TestAppContext, what: &str, then: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    let (_guard, handle, ws, seen) = a_page_with_the_keyboard(cx);
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| then(ws, window, cx))).expect("the window is open");
    frame(cx, handle);
    assert!(!seen.lost.get(), "{what}: the keyboard fell to the window itself, which hears no letter ({:?})", seen.asked.borrow());
    assert!(!seen.held.get(), "{what}: the page is not drawn and still has the keyboard ({:?})", seen.asked.borrow());
    assert_eq!(seen.gave_back.get(), 1, "{what}: the keyboard was given back to the window's own view once, in that frame ({:?})", seen.asked.borrow());
    frame(cx, handle);
    assert_ne!(seen.ended_holding.get(), Some(true), "{what}: the pages ended with the keyboard in them");
}

#[gpui_kit::test]
fn another_tab_in_front_gives_the_keyboard_back_in_that_frame(cx: &mut TestAppContext) {
    went_back_in_that_frame(cx, "another tab in front", |ws, window, cx| ws.run_command(Command::PreviousTab, window, cx));
}

#[gpui_kit::test]
fn a_card_over_the_page_gives_the_keyboard_back_in_that_frame(cx: &mut TestAppContext) {
    went_back_in_that_frame(cx, "the history card over the page", |ws, _, cx| ws.native_history_over_the_page(cx));
}

#[gpui_kit::test]
fn a_closed_pane_gives_the_keyboard_back_in_that_frame(cx: &mut TestAppContext) {
    went_back_in_that_frame(cx, "the pane of the Browser closed", |ws, window, cx| ws.run_command(Command::ClosePane, window, cx));
}

#[gpui_kit::test]
fn a_setting_changed_to_pictures_gives_the_keyboard_back_in_that_frame(cx: &mut TestAppContext) {
    went_back_in_that_frame(cx, "the setting changed to pictures", |ws, _, _| ws.config.browser_view = Some(BrowserView::Mirror));
}

#[gpui_kit::test]
fn a_keyboard_that_fell_to_the_window_is_given_back_by_the_next_frame(cx: &mut TestAppContext) {
    let (_guard, handle, ws, seen) = a_page_with_the_keyboard(cx);
    // The window's focus goes somewhere else (the address field stands for the Thread's own) and, in the same breath, the system takes the page out of the window and puts it back, as
    // the window's composition does whenever its layers change: whoever had the keyboard in it has lost it, and the window itself has it. No frame comes between the two (a frame
    // may be drawn as soon as an update ends, and it would give the keyboard back before the page lost it), and the page did not give it back in a frame of its own.
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.browser_edit_address(window, cx);
                assert!(seen.held.get(), "the page still has the keyboard: {:?}", seen.asked.borrow());
                seen.hide_or_take_out();
                assert!(seen.lost.get(), "the keyboard fell to the window itself");
            })
        })
        .expect("the window is open");
    frame(cx, handle);
    assert!(!seen.lost.get(), "the keyboard stayed with the window itself, which hears no letter ({:?})", seen.asked.borrow());
    assert_eq!(seen.gave_back.get(), 1, "the keyboard was given back to the window's own view, once ({:?})", seen.asked.borrow());
    assert_eq!(seen.asked.borrow().last(), Some(&false), "the page was not asked to take it again ({:?})", seen.asked.borrow());
}

#[gpui_kit::test]
fn a_window_with_no_pages_is_asked_each_frame_whether_the_keyboard_fell_to_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        ws
    });
    assert!(!cx.update(|cx| ws.read(cx).native_active()), "this window has no pages");
    let seen = Rc::new(Seen::default());
    let _keyboard = seam::install(Rc::new(StandIn(seen.clone())));
    frame(cx, handle);
    assert!(seen.asked.borrow().is_empty(), "the keyboard is with the window's own view, and a frame leaves it there ({:?})", seen.asked.borrow());
    seen.lost.set(true);
    frame(cx, handle);
    assert!(!seen.lost.get(), "the keyboard stayed with the window itself, which hears no letter ({:?})", seen.asked.borrow());
    assert_eq!(seen.gave_back.get(), 1, "the keyboard was given back to the window's own view, once ({:?})", seen.asked.borrow());
    frame(cx, handle);
    assert_eq!(seen.gave_back.get(), 1, "and a frame after that leaves it there ({:?})", seen.asked.borrow());
}
