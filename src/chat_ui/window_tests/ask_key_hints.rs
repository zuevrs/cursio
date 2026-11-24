//! The keys that the buttons of an ask say (`b2060`, N04). `Reject` wears `Esc` at all times, and Escape refuses as the button does (one act, one
//! answer). Return's cap is on the button that the keyboard's ring is round and on none before the keyboard has been used in the card, because a
//! Return before that answers nothing; and a question's `Skip` wears `Esc` and its button that sends wears `↵`, dim while it cannot send, with the
//! row as wide as it was.

use super::permit_card::{asked, inside};
use super::*;
use crate::chat_ui::ask_card::Act;

/// A key, and the frame that follows it.
fn press(window: &mut Window, cx: &mut App, keys: &str) {
    window.press(keys, cx);
    window.render_frame(cx);
}

/// The caps that a frame draws, in the order of their names.
fn caps_of(boxes: &Boxes) -> Vec<String> {
    let mut names = names_with(boxes, "chat-key-ask-");
    names.sort();
    names
}

/// Whether the answer `choice` to ask 1 was told to the agent.
fn answered(choice: usize) -> bool {
    said_so().iter().any(|said| matches!(said, chat::Input::Answer { ask: 1, choice: Some(at) } if *at == choice))
}

#[gpui_kit::test]
fn reject_says_escape_inside_its_button_and_escape_refuses_as_the_button_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        let cap = *boxes.get("chat-key-ask-1-esc").unwrap_or_else(|| panic!("Reject says Escape: {:?}", names_with(&boxes, "chat-")));
        assert!(inside(cap, boxes["chat-ask-1-2"]), "the cap stands inside Reject: {cap:?} in {:?}", boxes["chat-ask-1-2"]);
        // The cap is a cap: a key's own size, not a stretch of the button.
        assert!(cap.2 < boxes["chat-ask-1-2"].2 && cap.3 <= 18.5, "{cap:?}");
        // Nothing else says Escape, and Allow says no Return while the keyboard has not been used in the card (a Return answers nothing there).
        assert_eq!(caps_of(&boxes), ["chat-key-ask-1-esc"], "{:?}", caps_of(&boxes));
        press(window, cx, "escape");
    })
    .unwrap();
    assert!(answered(2), "Escape refused with the offer that the Reject button has: {:?}", said_so());
    assert!(!answered(0) && !answered(1), "and allowed nothing");
}

#[gpui_kit::test]
fn the_button_reject_answers_what_escape_answers(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        click_on(window, cx, "chat-ask-1-2");
    })
    .unwrap();
    assert_eq!(said_so(), [chat::Input::Answer { ask: 1, choice: Some(2) }], "the press on Reject is the same single answer as Escape");
}

#[gpui_kit::test]
fn return_is_said_by_the_button_the_keyboard_is_on_and_by_none_before_that(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        let rest = drawn_at(window, cx, 900.0);
        assert!(!rest.contains_key("chat-key-ask-1-return"), "no Return before the keyboard was used in the card: {:?}", names_with(&rest, "chat-key-ask-"));
        // The first Tab puts the ring on `Allow once`, the primary button, and it says Return.
        press(window, cx, "tab");
        let on_allow = drawn_again(window, cx);
        let cap = *on_allow.get("chat-key-ask-1-return").unwrap_or_else(|| panic!("Allow says Return: {:?}", names_with(&on_allow, "chat-key-ask-")));
        assert!(inside(cap, on_allow["chat-ask-1-0"]), "the cap is inside Allow: {cap:?} in {:?}", on_allow["chat-ask-1-0"]);
        // MENDED to the new fact (b3605): `Always allow` says its own key, Shift and Return, wherever the ring is but on it; it said none then.
        assert_eq!(caps_of(&on_allow), ["chat-key-ask-1-esc", "chat-key-ask-1-return", "chat-key-ask-1-shift-return"], "Reject still says Escape, and nothing else says Return");
        assert!(inside(on_allow["chat-key-ask-1-shift-return"], on_allow["chat-ask-session-1"]), "the key of Always allow stands inside it");
        // The ring goes on to `Always allow`, and Return is said there and no longer on Allow.
        press(window, cx, "tab");
        let on_always = drawn_again(window, cx);
        assert!(inside(on_always["chat-key-ask-1-return"], on_always["chat-ask-session-1"]), "the cap goes with the ring to Always allow");
        assert_eq!(caps_of(&on_always), ["chat-key-ask-1-esc", "chat-key-ask-1-return"]);
        // On `Reject` Return refuses, as Escape does, and the button keeps the ONE key that it always says (Escape: two caps on it would take the room that the line's other
        // words were given), so no other button says Return either; and the Return pressed there does what Reject does.
        press(window, cx, "tab");
        let on_reject = drawn_again(window, cx);
        assert_eq!(caps_of(&on_reject), ["chat-key-ask-1-esc", "chat-key-ask-1-shift-return"], "Reject says Escape, Always allow says its own key, and nothing says Return while the ring is round Reject");
        assert!(inside(on_reject["chat-key-ask-1-esc"], on_reject["chat-ask-1-2"]), "and the cap stands inside Reject");
        press(window, cx, "enter");
    })
    .unwrap();
    assert!(answered(2) && !answered(0), "Return on the button that said it did what it said: {:?}", said_so());
}

/// A question of three choices to pick SEVERAL of: it has `Skip` and a button that sends, which sends none of them too (a key needs a pick).
fn which_parsers() -> Event {
    Event::Ask {
        id: 21,
        what: AskKind::Question,
        title: "Which parsers?".into(),
        details: vec![],
        offers: vec!["Hand-written".into(), "nom".into(), "pest".into()],
        shape: chat::Shape { multi: true, ..chat::Shape::default() },
    }
}

#[gpui_kit::test]
fn a_question_says_escape_on_skip_and_return_on_its_button_that_sends_dim_until_it_can_with_the_row_as_wide_as_it_was(cx: &mut TestAppContext) {
    let said = vec![Event::User { text: "choose".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }, which_parsers()];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            window.focus(&view.focus, cx);
            view.ask_sync(window, cx);
        });
    })
    .unwrap();
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        let before = drawn_at(window, cx, 900.0);
        let (skip, esc) = (before["chat-ask-21-skip"], *before.get("chat-key-ask-21-esc").unwrap_or_else(|| panic!("Skip says Escape: {:?}", names_with(&before, "chat-"))));
        assert!(inside(esc, skip), "the cap stands inside Skip: {esc:?} in {skip:?}");
        let (send, back) = (before["chat-ask-21-send"], *before.get("chat-key-ask-21-return").unwrap_or_else(|| panic!("the button that sends says Return: {:?}", names_with(&before, "chat-"))));
        assert!(inside(back, send), "the cap stands inside the button that sends: {back:?} in {send:?}");
        // Nothing is picked: the button sends the empty list, and the cap stands on it as it will when a row is picked.
        view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
        let after = drawn_again(window, cx);
        // The row does not move when the button can send.
        for name in ["chat-ask-21-skip", "chat-ask-21-send", "chat-key-ask-21-esc", "chat-key-ask-21-return"] {
            let (was, is) = (before[name], after[name]);
            assert!((was.0 - is.0).abs() < 0.5 && (was.2 - is.2).abs() < 0.5, "{name} moved when a row was picked: {was:?} {is:?}");
        }
        press(window, cx, "escape");
    })
    .unwrap();
    assert_eq!(said_so(), [chat::Input::Answer { ask: 21, choice: None }], "Escape lets the question go, as Skip does");
}

#[gpui_kit::test]
fn the_buttons_say_their_keys_where_the_line_has_room_for_them_and_a_narrow_card_has_the_plain_buttons_in_the_line_they_were_in(cx: &mut TestAppContext) {
    use super::permit_card::{drawn_with_card_of, BUTTONS};
    let (_guard, handle, _terminal, _view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        // The cards of the panes of 360 and 700 points (a card is the pane less 84).
        for (card, says) in [(276.0, false), (616.0, true)] {
            let boxes = drawn_with_card_of(window, cx, card);
            assert_eq!(caps_of(&boxes), if says { vec!["chat-key-ask-1-esc".to_string()] } else { Vec::new() }, "a card of {card}: {:?}", caps_of(&boxes));
            // Reject and Allow stand side by side in every card, with the cap or without it, and nothing is cut by the card's edge.
            let (reject, allow) = (boxes[BUTTONS[1]], boxes[BUTTONS[2]]);
            assert!((reject.1 - allow.1).abs() < 0.5, "Reject and Allow are in one line in a card of {card}: {reject:?} {allow:?}");
        }
    })
    .unwrap();
}
