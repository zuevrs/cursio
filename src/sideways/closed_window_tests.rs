//! The boxes that go sideways are kept for each window by the number that GPUI gave it (`SCROLLERS`), and no window that is opened later is given that number. A window that is closed and leaves
//! its list behind keeps the handles of what its last frame offered for as long as the app runs: one list for each window that ever drew a Thread.

use super::*;
use gpui_kit::{AppContext as _, Context, IntoElement, Render, TestAppContext, WindowOptions, div};

/// A window with nothing in it.
struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Whether the table holds a list for `window`, empty or not.
fn kept_for(window: WindowId) -> bool {
    SCROLLERS.with(|all| all.borrow().contains_key(&window))
}

#[gpui_kit::test]
fn a_window_that_is_closed_takes_what_its_last_frame_offered_with_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    // The app puts this on at its start, and it holds for every window after.
    cx.update(forget_closed_windows);
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Blank)).expect("a window").0
    });
    let id = handle.window_id();
    assert!(!kept_for(id), "a window that has drawn no box has no list");
    // A frame as the window of the app builds it: it begins, and a block of code in it offers its scroll.
    cx.update_window(handle, |_, window, _| {
        begin_frame(window);
        offer(window, &ScrollHandle::new());
    })
    .expect("the window is open");
    assert!(kept_for(id), "a window keeps the list of what its frame offered");
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
    assert!(!kept_for(id), "the window is closed, and the list of what it offered is still kept");
}

/// A window that opens after another closed has a number of its own: what its frame offers is a list of its own, the list of the window that closed does not come back, and the handle of the
/// closed window reaches no window at all, so it cannot reach the one that was opened after it.
#[gpui_kit::test]
fn a_window_opened_after_one_was_closed_has_a_list_of_its_own_and_the_closed_one_stays_gone(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    cx.update(forget_closed_windows);
    let open = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Blank)).expect("a window").0
        })
    };
    let offer_a_box = |cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle| {
        cx.update_window(handle, |_, window, _| {
            begin_frame(window);
            offer(window, &ScrollHandle::new());
        })
        .expect("the window is open");
    };
    let first = open(cx);
    let closed = first.window_id();
    offer_a_box(cx, first);
    assert!(kept_for(closed), "the first window keeps the list of what its frame offered");
    cx.update_window(first, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
    let second = open(cx);
    let opened = second.window_id();
    assert_ne!(opened, closed, "a window that opens later is not given the number of the one that closed");
    assert!(!kept_for(closed) && !kept_for(opened), "neither the closed window nor the one that has drawn no box has a list");
    offer_a_box(cx, second);
    assert!(kept_for(opened), "the window that opened later keeps a list of its own");
    assert!(!kept_for(closed), "a frame of the window that opened later does not bring back the list of the one that closed");
    assert!(cx.update_window(first, |_, _, _| ()).is_err(), "the handle of the closed window reaches no window, and not the one opened after it");
}
