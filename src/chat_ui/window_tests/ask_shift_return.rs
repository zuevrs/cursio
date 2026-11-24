//! Shift and Return on the card of a permission (b3605): `Always allow`, wherever the keyboard's ring is, as Cursor's card lets a command run and keeps it allowed with that chord.
//! The guard is `Return`'s own: nothing is answered before the keyboard has been used in the card.

use super::permit_card::asked;
use super::*;

/// A key, and the frame that follows it.
fn press(window: &mut Window, cx: &mut App, keys: &str) {
    window.press(keys, cx);
    window.render_frame(cx);
}

#[gpui_kit::test]
fn shift_and_return_is_always_allow_wherever_the_ring_is_once_the_keyboard_was_used_in_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        // The card came up under the keyboard and nothing in it was used: the chord answers nothing, as Return does not.
        press(window, cx, "shift-enter");
    })
    .unwrap();
    assert!(said_so().is_empty(), "no answer before the keyboard was used in the card: {:?}", said_so());
    cx.update(|cx| assert!(view.read(cx).session_allowed_tools.is_empty(), "and nothing is allowed"));

    cx.update_window(handle, |_, window, cx| {
        // The first Tab puts the ring on `Allow once`, which is the button that Return presses: the chord is the other button's.
        press(window, cx, "tab");
        press(window, cx, "shift-enter");
    })
    .unwrap();
    cx.update(|cx| {
        let view = view.read(cx);
        assert!(view.session_allowed_tools.contains("execute:cargo test"), "the kind of command is allowed for the session: {:?}", view.session_allowed_tools);
        assert!(view.govern.answered.contains(&1), "and the ask was answered");
    });
    assert!(said_so().iter().any(|said| matches!(said, chat::Input::Answer { ask: 1, choice: Some(_) })), "the agent was told yes: {:?}", said_so());
}

#[gpui_kit::test]
fn plain_return_on_allow_once_still_allows_once_and_keeps_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        press(window, cx, "tab");
        press(window, cx, "enter");
    })
    .unwrap();
    cx.update(|cx| {
        let view = view.read(cx);
        assert!(view.session_allowed_tools.is_empty(), "Return on Allow once keeps nothing allowed: {:?}", view.session_allowed_tools);
    });
    assert!(said_so().iter().any(|said| matches!(said, chat::Input::Answer { ask: 1, choice: Some(0) })), "the agent was told Allow once: {:?}", said_so());
}
