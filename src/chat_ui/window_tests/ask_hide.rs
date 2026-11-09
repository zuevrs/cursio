//! Hide and Option-H for the card of a question that waits (`build156_when_things_go_away`, D6): the chevron of the card's head is called `Hide` and the pill it shuts to
//! `Show`, and Option-H does what both do, from wherever the keyboard is in the Thread, and again to bring the card back. A Thread with no question leaves the key to the
//! letter it types. No agent runs: the Thread is told that the agent asks leave to run a command.

use super::*;

/// A window whose field had the keyboard when the agent asked leave to run a command: the card has taken the keyboard.
fn asked(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let said = vec![Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        let ask = permission(1, "cargo test", "execute", vec![Detail::Output("$ cargo test --release".into())]);
        terminal.update(cx, |terminal, cx| terminal.hears(&ask, cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

/// A key, and the frames that follow it.
fn press(window: &mut Window, cx: &mut App, keys: &str) -> Boxes {
    window.press(keys, cx);
    drawn_again(window, cx)
}

#[gpui_kit::test]
fn option_h_shuts_the_card_to_its_pill_and_opens_it_again_and_the_key_is_heard_the_second_time(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        let open = drawn_at(window, cx, 900.0);
        assert!(open.contains_key("chat-ask-1") && open.contains_key("chat-ask-1-shut"), "the card and its chevron stand: {:?}", names_with(&open, "chat-ask-"));
        assert!(!open.contains_key("chat-ask-1-open"), "and no pill");

        let shut = press(window, cx, "alt-h");
        assert!(shut.contains_key("chat-ask-1-open") && !shut.contains_key("chat-ask-1"), "Option-H shuts the card to its pill: {:?}", names_with(&shut, "chat-ask-"));
        assert!(view.read(cx).ask.draft.shut);

        let again = press(window, cx, "alt-h");
        assert!(again.contains_key("chat-ask-1") && !again.contains_key("chat-ask-1-open"), "and the second press brings it back: {:?}", names_with(&again, "chat-ask-"));
        assert!(!view.read(cx).ask.draft.shut);
        assert!(view.read(cx).ask.focus.is_focused(window), "the card has the keyboard again, as it had when it came up over the empty field");
    })
    .unwrap();
    assert!(said_so().is_empty(), "hiding a question answers nothing: {:?}", said_so());
}

#[gpui_kit::test]
fn the_chevron_and_the_pill_do_what_the_key_does_and_the_key_follows_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = asked(cx);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        click_named(window, cx, "chat-ask-1-shut");
        let shut = drawn_again(window, cx);
        assert!(shut.contains_key("chat-ask-1-open") && !shut.contains_key("chat-ask-1"), "the chevron shuts the card: {:?}", names_with(&shut, "chat-ask-"));
        // The key opens what the chevron shut.
        let open = press(window, cx, "alt-h");
        assert!(open.contains_key("chat-ask-1") && !open.contains_key("chat-ask-1-open"), "Option-H opens what the chevron shut: {:?}", names_with(&open, "chat-ask-"));
        // And the pill opens what the key shut.
        let shut = press(window, cx, "alt-h");
        assert!(shut.contains_key("chat-ask-1-open"));
        click_named(window, cx, "chat-ask-1-open");
        let back = drawn_again(window, cx);
        assert!(back.contains_key("chat-ask-1") && !back.contains_key("chat-ask-1-open"), "the pill opens what the key shut: {:?}", names_with(&back, "chat-ask-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn with_no_question_option_h_is_not_taken_and_the_words_are_the_cards(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let taken = view.update(cx, |view, cx| view.ask_toggle_shut(window, cx));
        assert!(!taken, "no card, no key: Option-H is the letter's, as it was");
        assert!(!view.read(cx).ask.draft.shut, "and nothing was shut");
    })
    .unwrap();
    assert_eq!((ask_card::HIDE, ask_card::SHOW, ask_card::shut_key()), ("Hide", "Show", "\u{2325}H"), "the words of the control and its key, as the tooltips say them");
}
