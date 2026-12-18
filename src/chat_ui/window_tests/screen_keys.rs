//! Where the keyboard is once the person has pressed a control of the share's cards from the keys (`ChatView::share_keyboard_back`): Start showing, the lit button that stops a share, and
//! Dismiss each go with the press that was made on them, and the keyboard goes back to the field, where it came from, and not to a control that is no longer drawn. The controller is the test's
//! own and the windows are those of a screen that is not there; every key is the test's: nothing real is pressed.

use super::composer_axis::drawn_in;
use super::menus_and_slash::drawn_again;
use super::mentions_and_drafts::click_on;
use super::screen_share::{Connected, hello, redraw, step};
use super::*;
use crate::screen::attended_ui as share;

/// The keyboard is brought from the field to the stop of the Tab key that is called `name`, as Tab brings it, and Enter is pressed on it (a key down and a key up, which GPUI takes for a click).
fn enter_on(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.render_frame(cx);
        let mut reached = false;
        for _ in 0..60 {
            window.press("tab", cx);
            window.render_frame(cx);
            if crate::controls::stop_here(window).as_deref() == Some(name) {
                reached = true;
                break;
            }
        }
        assert!(reached, "Tab reaches {name}");
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    redraw(cx);
}

/// Whether the field has the keyboard once the window has drawn what the press changed.
fn field_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).focus.is_focused(window)
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_press_from_the_keys_on_a_control_of_the_share_gives_the_keyboard_back_to_the_field(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    // A window is chosen from the list: the card asks, with Cancel and Start showing.
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
        drawn_again(window, cx);
        click_on(window, cx, "chat-screen-window");
    })
    .unwrap();
    cx.run_until_parked();
    redraw(cx);
    assert!(matches!(step(), share::Step::Preview(_)), "asked about: {:?}", step());
    // Start showing, from the keys: the share is begun, and the keyboard is in the field.
    enter_on(cx, handle, &view, "chat-screen-go");
    assert!(matches!(step(), share::Step::Starting(_)), "the share is being begun: {:?}", step());
    assert!(field_has_the_keyboard(cx, handle, &view), "the keyboard is in the field after Start showing, and not on a button that has gone");
    // It goes on, and the lit button stops it, from the keys.
    share::with(|ui| ui.apply(share::Event::Granted { frame: None }));
    redraw(cx);
    assert!(matches!(step(), share::Step::Live(_)), "the share goes on: {:?}", step());
    enter_on(cx, handle, &view, "chat-screen");
    assert!(matches!(step(), share::Step::Ended(share::Ended { why: share::EndWhy::Person, .. })), "the share is over, by the person: {:?}", step());
    assert!(field_has_the_keyboard(cx, handle, &view), "the keyboard is in the field after the lit button stopped the share");
    // The card that says how it ended is dismissed from the keys.
    enter_on(cx, handle, &view, "chat-screen-dismiss");
    assert_eq!(step(), share::Step::Idle, "the card is gone");
    assert!(field_has_the_keyboard(cx, handle, &view), "the keyboard is in the field after Dismiss");
}
