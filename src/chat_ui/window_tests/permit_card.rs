//! The card that asks leave to run something, at the keyboard and in a narrow pane: where the ring of the keyboard is and what it takes from
//! the button, what Space does, and that no button is ever cut by the edge of the card.

use super::*;
use crate::design::MD;
use gpui_kit::{KeyBinding, NoAction};

/// A key, and the frame that follows it.
fn press(window: &mut Window, cx: &mut App, keys: &str) {
    window.press(keys, cx);
    window.render_frame(cx);
}

/// The three buttons of the card of ask 1, from the left: `Always allow` (the window's own, for the session), `Reject` and `Allow once`.
/// A script's box for a button is its label's; the button's own fill goes `ask_card::BUTTON_PAD` beyond it at each side.
pub(super) const BUTTONS: [&str; 3] = ["chat-ask-session-1", "chat-ask-1-2", "chat-ask-1-0"];

pub(super) type Box4 = (f32, f32, f32, f32);

/// What a button is drawn over, from the box of its label.
pub(super) fn pill(label: Box4) -> Box4 {
    (label.0 - ask_card::BUTTON_PAD, label.1, label.2 + 2.0 * ask_card::BUTTON_PAD, label.3)
}

/// What a card holds its things in: its box less the padding of its own (the box of a named thing is inside its border).
pub(super) fn inner(card: Box4) -> Box4 {
    (card.0 + MD, card.1 + MD, card.2 - 2.0 * MD, card.3 - 2.0 * MD)
}

/// A window whose field had the keyboard when the agent asked leave to run a command: the card has taken the keyboard, and the ring is on no
/// button yet (the keyboard has not been used in the card).
pub(super) fn asked(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let said = vec![Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    // What the app binds after the library's keys (`app.rs`): a chat with a permission waiting keeps Tab for itself. The window of a test has
    // only the library's keys, where Tab moves the keyboard from one control to the next and the chat is never told.
    cx.update(|cx| cx.bind_keys([KeyBinding::new("tab", NoAction, Some("Permit")), KeyBinding::new("shift-tab", NoAction, Some("Permit"))]));
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        let ask = permission(1, "cargo test", "execute", vec![Detail::Output("$ cargo test --release".into())]);
        terminal.update(cx, |terminal, cx| terminal.hears(&ask, cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        assert!(view.read(cx).ask.focus.is_focused(window), "the card took the keyboard when it came up over the empty field");
        assert!(!view.read(cx).ask.draft.keys, "and nothing in it has been used by the keyboard yet");
    })
    .unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

/// Whether the answer `choice` to ask 1 was told to the agent.
fn answered(choice: usize) -> bool {
    said_so().iter().any(|said| matches!(said, chat::Input::Answer { ask: 1, choice: Some(at) } if *at == choice))
}

/// `inner` is inside `outer` to the half point.
pub(super) fn inside(inner: Box4, outer: Box4) -> bool {
    inner.0 >= outer.0 - 0.5 && inner.1 >= outer.1 - 0.5 && inner.0 + inner.2 <= outer.0 + outer.2 + 0.5 && inner.1 + inner.3 <= outer.1 + outer.3 + 0.5
}

/// `inner` is inside `outer` to the whole point, not the half: a box is placed by the offsets of the boxes that hold it, each rounded to a whole point, and cut to its size from edges that are
/// rounded the same way, so where the lines over the foot of a card are not a whole number of points high the foot can stand a point lower than the heights over it add up to (the buttons
/// of a card of 276 points end a point under the room that holds them, and are drawn as they were). A button that is cut by the card's edge is more than that.
pub(super) fn inside_to_a_point(inner: Box4, outer: Box4) -> bool {
    inside((inner.0 + 0.5, inner.1 + 0.5, inner.2 - 1.0, inner.3 - 1.0), outer)
}

/// The window drawn so that the card of ask 1 is `card` points wide. A pane of 360 points in the window of the app gives the card 276 (the
/// pane has margins of its own and so has the thread), and the window of a chat alone gives it what is left after the thread's margins only.
pub(super) fn drawn_with_card_of(window: &mut Window, cx: &mut App, card: f32) -> Boxes {
    let probe = drawn_at(window, cx, 400.0);
    let margins = 400.0 - probe["chat-ask-1"].2;
    let boxes = drawn_at(window, cx, card + margins);
    assert!((boxes["chat-ask-1"].2 - card).abs() < 0.5, "the card is {card} points wide: {:?}", boxes["chat-ask-1"]);
    boxes
}

#[gpui_kit::test]
fn the_first_tab_shows_a_ring_round_allow_that_takes_nothing_from_the_button_and_space_on_it_answers(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        let rest = drawn_at(window, cx, 900.0);
        assert!(!rest.contains_key("chat-ask-1-ring"), "no ring while the keyboard is on no button: {:?}", names_with(&rest, "chat-ask-"));
        let allow_at_rest = rest["chat-ask-1-0"];
        // The first Tab goes to the primary button, which is Allow once.
        press(window, cx, "tab");
        let tabbed = drawn_again(window, cx);
        let ring = *tabbed.get("chat-ask-1-ring").unwrap_or_else(|| panic!("the ring is drawn after the first Tab: {:?}", names_with(&tabbed, "chat-ask-")));
        let allow = tabbed["chat-ask-1-0"];
        // The button is what it was but for the key that came on it: the same y, the same height and the same right edge (the foot stands flush right), the ring takes two points from
        // nothing. MENDED to the new fact (b2060, N04): the keyboard is on Allow now, so its Return shows on it (`Allow ↵`), and the button is as wide as its key is more.
        let cap = *tabbed.get("chat-key-ask-1-return").unwrap_or_else(|| panic!("Allow says its key once the keyboard is on it: {:?}", names_with(&tabbed, "chat-")));
        for (was, is, what) in [(allow_at_rest.1, allow.1, "y"), (allow_at_rest.3, allow.3, "height"), (allow_at_rest.0 + allow_at_rest.2, allow.0 + allow.2, "right edge")] {
            assert!((was - is).abs() < 0.25, "the {what} of Allow was {was} and is {is} with the ring on it");
        }
        let grew = allow.2 - allow_at_rest.2;
        assert!(grew >= cap.2 - 0.25 && grew <= cap.2 + 12.0, "Allow grew by {grew} for a key {} wide and the space before it", cap.2);
        // The ring lies round the button, outside its box by the two points of the ring of every control, so it is not drawn over its fill.
        let button = pill(allow);
        let want = (button.0 - 2.0, button.1 - 2.0, button.2 + 4.0, button.3 + 4.0);
        for (got, wanted, what) in [(ring.0, want.0, "x"), (ring.1, want.1, "y"), (ring.2, want.2, "width"), (ring.3, want.3, "height")] {
            assert!((got - wanted).abs() < 0.5, "the {what} of the ring is {got} and round Allow it is to be {wanted}: ring {ring:?}, Allow {allow:?}");
        }
        // Space presses it.
        assert!(said_so().is_empty(), "nothing was told yet");
        press(window, cx, "space");
    })
    .unwrap();
    assert!(answered(0), "Space on Allow once answered with it: {:?}", said_so());
}

#[gpui_kit::test]
fn the_ring_goes_with_the_keyboard_to_the_other_buttons_and_space_presses_the_one_that_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        press(window, cx, "tab");
        // The second Tab goes on round to the first button, `Always allow`, and the third to `Reject`: the ring is round the one it is on.
        press(window, cx, "tab");
        let on_always = drawn_again(window, cx);
        let (ring, always) = (on_always["chat-ask-1-ring"], pill(on_always["chat-ask-session-1"]));
        assert!((ring.0 - (always.0 - 2.0)).abs() < 0.5 && (ring.2 - (always.2 + 4.0)).abs() < 0.5, "the ring is round Always allow: {ring:?} and {always:?}");
        press(window, cx, "tab");
        let on_reject = drawn_again(window, cx);
        let (ring, reject) = (on_reject["chat-ask-1-ring"], pill(on_reject["chat-ask-1-2"]));
        assert!((ring.0 - (reject.0 - 2.0)).abs() < 0.5 && (ring.2 - (reject.2 + 4.0)).abs() < 0.5, "the ring is round Reject: {ring:?} and {reject:?}");
        press(window, cx, "space");
    })
    .unwrap();
    assert!(answered(2), "Space on Reject refused: {:?}", said_so());
    assert!(!answered(0), "and did not allow");
}

#[gpui_kit::test]
fn space_and_enter_answer_nothing_before_the_keyboard_has_been_used_in_the_card_and_nothing_when_the_key_is_held(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        // The card came up under the keyboard, and a key that was meant for the field (a space, a return) never lets a command run.
        press(window, cx, "space");
        press(window, cx, "enter");
        assert!(said_so().is_empty(), "nothing was answered by a key before the first Tab: {:?}", said_so());
        // With the ring on Allow, a Return that is held down (the one that came from a press on the Board, repeating) answers nothing either.
        press(window, cx, "tab");
        let held = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("enter").expect("a key"), is_held: true, prefer_character_input: false };
        window.dispatch_event(gpui_kit::PlatformInput::KeyDown(held), cx);
        window.render_frame(cx);
        assert!(said_so().is_empty(), "a held key is not an answer: {:?}", said_so());
        press(window, cx, "enter");
    })
    .unwrap();
    assert!(answered(0), "a Return that is pressed answers: {:?}", said_so());
}

#[gpui_kit::test]
fn the_first_tab_from_the_field_brings_the_keyboard_to_allow_with_the_same_ring(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        // The keyboard is in the field (the card did not take it, or it was given back), and the card is up.
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        press(window, cx, "tab");
        let boxes = drawn_again(window, cx);
        let (ring, allow) = (boxes["chat-ask-1-ring"], pill(boxes["chat-ask-1-0"]));
        assert!((ring.0 - (allow.0 - 2.0)).abs() < 0.5 && (ring.3 - (allow.3 + 4.0)).abs() < 0.5, "the ring is round Allow: {ring:?} and {allow:?}");
        assert!(view.read(cx).ask.focus.is_focused(window), "the keyboard is in the card");
    })
    .unwrap();
}

#[gpui_kit::test]
fn no_button_of_the_permission_card_is_outside_it_at_360_points_and_at_a_wide_pane_the_three_are_in_one_line(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        // The card of a pane of 360 points is 276 wide; then the ones a little wider, and the one of a wide pane.
        for card in [276.0f32, 300.0, 340.0, 600.0] {
            let boxes = drawn_with_card_of(window, cx, card);
            let room = inner(boxes["chat-ask-1"]);
            for name in BUTTONS {
                let button = pill(*boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn in a card of {card}: {:?}", names_with(&boxes, "chat-ask-"))));
                assert!(inside_to_a_point(button, room), "{name} {button:?} is outside the room {room:?} of a card of {card} points");
            }
        }
        // At the narrowest `Reject` and `Allow once` stay together, the first left of the second.
        let narrow = drawn_with_card_of(window, cx, 276.0);
        let (reject, allow) = (pill(narrow[BUTTONS[1]]), pill(narrow[BUTTONS[2]]));
        assert!((reject.1 - allow.1).abs() < 0.5 && reject.0 + reject.2 <= allow.0 + 0.5, "Reject is left of Allow once on one line: {reject:?} {allow:?}");
        // A wide pane has the three in one line, as it had.
        let wide = drawn_with_card_of(window, cx, 600.0);
        let tops: Vec<f32> = BUTTONS.iter().map(|name| wide[*name].1).collect();
        assert!(tops.iter().all(|top| (top - tops[0]).abs() < 0.5), "the three buttons are on one line in a card of 600 points: {tops:?}");
        assert!(wide[BUTTONS[0]].0 < wide[BUTTONS[1]].0 && wide[BUTTONS[1]].0 < wide[BUTTONS[2]].0, "from the left: Always allow, Reject, Allow once");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_ring_is_inside_the_card_on_every_button_at_360_points(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        drawn_with_card_of(window, cx, 276.0);
        // Round every button in turn, from the primary one on round to the first: Allow once, Always allow, Reject.
        for _ in 0..3 {
            press(window, cx, "tab");
            let boxes = drawn_again(window, cx);
            let (card, ring) = (boxes["chat-ask-1"], boxes["chat-ask-1-ring"]);
            assert!(inside(ring, card), "the ring {ring:?} is inside the card {card:?}");
        }
    })
    .unwrap();
}
