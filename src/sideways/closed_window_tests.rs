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
