//! `stop_here` asked by a view while it is drawn, in the first frame of a window: no frame has been drawn before that one, so the keyboard has no path to read
//! (GPUI indexes a tree with no node there, and panics). It says `None` in that frame, and once a frame stands it says the stop that has the keyboard, as it did.

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Context, Render, TestAppContext, WindowOptions};
use std::cell::RefCell;

/// A view of one control that is a stop of the Tab key. Each time it is drawn it asks `stop_here` and keeps what it was told, in order.
struct Asks {
    focus: FocusHandle,
    told: Rc<RefCell<Vec<Option<String>>>>,
}

impl Render for Asks {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.told.borrow_mut().push(stop_here(window));
        let theme = Theme::new(crate::theme::Appearance::Dark);
        key_stop(div().id("first-frame-stop").w(px(40.0)).h(px(40.0)), &self.focus, "first-frame-stop", &theme)
    }
}

#[gpui_kit::test]
fn asked_while_the_first_frame_is_drawn_it_says_none_and_once_a_frame_stands_it_says_the_stop(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let told = Rc::new(RefCell::new(Vec::new()));
    // The window draws its first frame before `open_window` gives it back, and the view asks in that frame.
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        let told = told.clone();
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|cx| Asks { focus: cx.focus_handle(), told })).expect("a window")
    });
    {
        let told = told.borrow();
        assert!(!told.is_empty(), "the view was drawn, and asked, when the window opened");
        assert!(told.iter().all(Option::is_none), "no frame stands yet, so nothing has the keyboard: {told:?}");
    }

    // The keyboard goes to the stop; the frame that is drawn next is asked of the frame that stands.
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let told = told.borrow();
    assert_eq!(told.last(), Some(&Some("first-frame-stop".to_string())), "a frame stands: the stop that has the keyboard is named: {told:?}");
}
