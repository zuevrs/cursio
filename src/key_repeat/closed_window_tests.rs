//! The table of the keys that are down is kept for each window by the number that GPUI gave it (`KEYS`), and no window that is opened later is given that number. A window that is closed and
//! leaves its table behind keeps it for as long as the app runs: one for each window that ever heard a key (the settings, a window of an agent that was taken out, the panels of the rail).

use super::*;
use crate::testkit::steps::press_keys;
use gpui_kit::{AppContext as _, Context, IntoElement, Render, TestAppContext, WindowOptions, div};

/// A window with nothing in it.
struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Whether the table of the keys holds a table for `window`.
fn kept_for(window: WindowId) -> bool {
    KEYS.with(|all| all.borrow().contains_key(&window))
}

#[gpui_kit::test]
fn a_window_that_is_closed_takes_the_table_of_its_keys_with_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    // The interceptor is the app's own, put on as the app does at its start.
    cx.update(install);
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Blank)).expect("a window").0
    });
    let id = handle.window_id();
    assert!(!kept_for(id), "a window that has heard no key has no table");
    press_keys(cx, handle, "a");
    assert!(kept_for(id), "the interceptor keeps a table for a window that has heard a key");
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
    assert!(!kept_for(id), "the window is closed, and the table of its keys is still kept");
}

/// A window that opens after another closed has a number of its own: its keys are a table of theirs, a press in it does not bring back the table of the window that closed, and the handle of the
/// closed window reaches no window at all, so it cannot reach the one that was opened after it.
#[gpui_kit::test]
fn a_window_opened_after_one_was_closed_has_a_table_of_its_own_and_the_closed_one_stays_gone(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    cx.update(install);
    let open = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Blank)).expect("a window").0
        })
    };
    let first = open(cx);
    let closed = first.window_id();
    press_keys(cx, first, "a");
    assert!(kept_for(closed), "the first window has heard a key");
    cx.update_window(first, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
    let second = open(cx);
    let opened = second.window_id();
    assert_ne!(opened, closed, "a window that opens later is not given the number of the one that closed");
    assert!(!kept_for(closed) && !kept_for(opened), "neither the closed window nor the one that has heard nothing has a table");
    press_keys(cx, second, "b");
    assert!(kept_for(opened), "the window that opened later keeps a table of its own");
    assert!(!kept_for(closed), "a press in the window that opened later does not bring back the table of the one that closed");
    assert!(cx.update_window(first, |_, _, _| ()).is_err(), "the handle of the closed window reaches no window, and not the one opened after it");
}
