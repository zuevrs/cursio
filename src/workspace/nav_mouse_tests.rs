//! The side buttons of a mouse go back and forward through the places the person was in, as `⌥⌘[` and `⌥⌘]` do (`nav_history.rs`). A script cannot press a button 4 or 5 of a mouse (the harness
//! has the three), so the proof is the window's own input path, given the events such a mouse makes.

use super::nav_history_tests::{front, open, said};
use super::*;
use crate::testkit::steps::press_keys as press;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseUpEvent, NavigationDirection, TestAppContext};

/// A press and a release of one of the two side buttons at this point of the window, as a mouse makes them, and the frame after it.
fn side(cx: &mut TestAppContext, handle: AnyWindowHandle, direction: NavigationDirection) {
    let button = MouseButton::Navigate(direction);
    let position = gpui_kit::point(gpui_kit::px(500.0), gpui_kit::px(400.0));
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(MouseDownEvent { button, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(), cx);
        let _ = window.dispatch_event(MouseUpEvent { button, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_back_button_of_a_mouse_goes_back_and_the_forward_button_goes_forward_as_the_keys_do(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 0);
    press(cx, handle, "cmd-2");
    press(cx, handle, "cmd-3");
    assert_eq!(front(cx, &view), 3);
    side(cx, handle, NavigationDirection::Back);
    assert_eq!(front(cx, &view), 2, "one place back, where the key would go");
    side(cx, handle, NavigationDirection::Back);
    assert_eq!(front(cx, &view), 1, "and one more: the tab where it began");
    side(cx, handle, NavigationDirection::Forward);
    assert_eq!(front(cx, &view), 2, "forward to the second place");
    side(cx, handle, NavigationDirection::Forward);
    assert_eq!(front(cx, &view), 3);
}

#[gpui_kit::test]
fn a_button_that_has_nowhere_to_go_says_so_as_the_key_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2], 0);
    side(cx, handle, NavigationDirection::Back);
    assert_eq!(front(cx, &view), 1, "there is nothing before the first place");
    assert_eq!(said(cx, &view).as_deref(), Some("Nothing to go back to"));
    side(cx, handle, NavigationDirection::Forward);
    assert_eq!(front(cx, &view), 1, "and nothing after the last");
    assert_eq!(said(cx, &view).as_deref(), Some("Nothing to go forward to"));
}
