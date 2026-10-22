//! The Usage card is put away by Esc and by a press beside it, and the keyboard goes back to the pane, not into the handle of the card that is
//! gone. The scrim tracks a focus handle, and GPUI gives the focus to such an element at every mouse down, in a step that comes AFTER the
//! element's own listeners (the sheets of a task had it, `tasks/click_away_tests.rs`): the press that put the card away first gave the
//! keyboard back to the pane (`usage_close`) and then that step moved it into the scrim's handle, which is not drawn any more, so no
//! shortcut worked until the next click on a pane. The listeners of the scrim say `prevent_default`, which is how GPUI is told that the
//! focus is already where it belongs. Where the card stands and how it is shut otherwise is `usage_place_tests`; Tab is `usage_card_keys_tests`.

use super::panel_foot_tests::Scaled;
use super::usage_card_keys_tests::{keyboard, open_by_a_click, press, scene};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A press and a let-go of `button` at a point of the window, then the frames after it.
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, button: gpui_kit::MouseButton, x: f32, y: f32) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
            cx,
        );
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The keyboard is in the window and not in the handle of a card that is gone: the key that puts the keyboard in the Sessions panel (`⌥⌘S`,
/// bound in the window's own context) does it. With the keyboard in a handle that is not in the window, no binding of the window is found
/// and nothing happens, which is how the fault of a click beside a sheet looked: every shortcut was dead until the next click on a pane.
fn assert_shortcuts_work(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, what: &str) {
    press(cx, handle, "cmd-alt-s");
    let at = keyboard(cx, handle, workspace);
    assert_eq!(at.stop.as_deref(), Some("sessions-list"), "{what}: a shortcut of the window did nothing, the keyboard is not in the window: {at:?}");
}

#[gpui_kit::test]
fn esc_puts_the_card_away_and_the_keyboard_is_in_the_pane_and_not_in_the_handle_of_the_card(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    open_by_a_click(cx, handle, &workspace);
    press(cx, handle, "escape");
    let at = keyboard(cx, handle, &workspace);
    assert!(!at.open, "Esc does not put the card away: {at:?}");
    assert!(!at.in_card, "the keyboard stayed in the card that was put away: {at:?}");
    assert!(at.in_pane, "the keyboard did not go back to the pane: {at:?}");
    assert_shortcuts_work(cx, handle, &workspace, "after Esc");
}

#[gpui_kit::test]
fn a_press_beside_the_card_puts_it_away_and_the_keyboard_is_in_the_pane_and_not_in_the_handle_of_the_card(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    for (what, button) in [("a click", gpui_kit::MouseButton::Left), ("a right click", gpui_kit::MouseButton::Right)] {
        open_by_a_click(cx, handle, &workspace);
        // The middle of the window: the scrim, beside the card, which stands on the foot at the bottom left.
        press_at(cx, handle, button, 900.0, 300.0);
        let at = keyboard(cx, handle, &workspace);
        assert!(!at.open, "{what} beside the card does not put it away: {at:?}");
        assert!(!at.in_card, "{what} beside the card left the keyboard in the card that was put away: every shortcut is dead until the next click on a pane: {at:?}");
        assert!(at.in_pane, "{what} beside the card did not give the keyboard back to the pane: {at:?}");
        assert_shortcuts_work(cx, handle, &workspace, what);
        // The next round begins with the keyboard in the pane, as the first did.
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    }
}
