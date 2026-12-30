//! Keyboard focus returns to the composer when a sharing control disappears.
use super::composer_axis::drawn_in;
use super::menus_and_slash::drawn_again;
use super::mentions_and_drafts::click_on;
use super::screen_share::{Connected, hello, redraw, step};
use super::*;
use crate::screen::attended_ui as share;

fn open_share(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) {
    drawn_in(window, cx, 860.0);
    view.update(cx, |chat, cx| chat.header_share(gpui_kit::point(gpui_kit::px(800.0), gpui_kit::px(36.0)), window, cx));
    drawn_again(window, cx);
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
    // Enter submits the selected window directly from the header picker.
    cx.update_window(handle, |_, window, cx| {
        open_share(&view, window, cx);
        window.press("enter", cx);
    }).unwrap();
    cx.run_until_parked();
    redraw(cx);
    assert!(matches!(step(), share::Step::Starting(_)), "the share is being begun: {:?}", step());
    assert!(field_has_the_keyboard(cx, handle, &view), "the keyboard is in the field after Start showing, and not on a button that has gone");
    // Stop from the same header menu after the grant.
    share::with(|ui| ui.apply(share::Event::Granted { frame: None }));
    redraw(cx);
    assert!(matches!(step(), share::Step::Live(_)), "the share goes on: {:?}", step());
    cx.update_window(handle, |_, window, cx| {
        open_share(&view, window, cx);
        click_on(window, cx, "voice-access-stop");
    }).unwrap();
    cx.run_until_parked();
    redraw(cx);
    assert!(matches!(step(), share::Step::Ended(share::Ended { why: share::EndWhy::Person, .. })), "the share is over, by the person: {:?}", step());
    assert!(field_has_the_keyboard(cx, handle, &view), "the keyboard is in the field after Stop");
    // A deliberate Stop needs no second click. Unexpected loss still has its recovery card.
    cx.update_window(handle, |_, window, cx| {
        let drawn = drawn_in(window, cx, 860.0);
        assert!(!drawn.contains_key("chat-screen-dismiss") && !drawn.contains_key("chat-screen-card-strip"));
    }).unwrap();
}
