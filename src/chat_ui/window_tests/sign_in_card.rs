//! The card that asks to sign in (`build240`, his A712: «и вот такие смущают сообщения как у pi», and his A710 that took `Not now` away): it says the fact
//! (`pi is not signed in`), one line of what to do and one button `Sign in` for the one way there is, and no button that lets it be: leaving is Escape. A name that
//! is a command (`Launch pi in the terminal`) is no label, a letter badge on a card with nothing to choose from is a question that is not asked, and what the agent
//! said of why is behind `Details`, in plain words, never in a block. While the card waits nothing runs, so the field's button is the arrow, not the square that
//! stops. No agent runs: the window is told by hand what the engine puts up.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat_ui::Detail;
use crate::chat::AskKind;
use crate::chat_ui::ask_card::{SIGN_IN, SIGN_IN_NOTE, send_label};

/// What the agent said of why it wants signing in, as the engine keeps it for the card.
const WHY: [&str; 2] = ["No API key found for the default provider.", "Use /login to log into a provider."];

/// The card the engine puts up for an agent that is not signed in: the ways it offers (the names that a person reads, and what the agent says of each way under
/// it) and what the agent said of why.
fn asks_to_sign_in(id: u64, who: &str, ways: &[(&str, &str)]) -> Event {
    Event::Ask {
        id,
        what: AskKind::Question,
        title: format!("{who} is not signed in"),
        details: WHY.iter().map(|line| Detail::Output((*line).to_string())).collect(),
        offers: ways.iter().map(|(name, _)| (*name).to_string()).collect(),
        shape: chat::Shape { notes: ways.iter().map(|(_, about)| (*about).to_string()).collect(), sign_in: true, ..chat::Shape::default() },
    }
}

/// The names of the boxes of one card that are drawn.
fn names_of(boxes: &Boxes, id: u64) -> Vec<String> {
    let prefix = format!("chat-ask-{id}-");
    let mut names: Vec<String> = boxes.keys().filter(|name| name.starts_with(&prefix)).map(|name| name.to_string()).collect();
    names.sort();
    names
}

fn drawn(names: &[String], wanted: &str) -> bool {
    names.iter().any(|name| name == wanted)
}

const ONE_WAY: [(&str, &str); 1] = [("Sign in in a terminal", "runs pi's own login")];

#[gpui_kit::test]
fn a_sign_in_with_one_way_is_a_line_and_one_button_with_no_letter_no_block_no_not_now_and_its_details_shut(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(41, "pi", &ONE_WAY)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let (ask, ix) = view.read(cx).ask_now(cx).expect("the card that asks");
            let spec = view.read(cx).ask_spec(&ask, ix, cx);
            assert!(spec.sign_in, "{spec:?}");
            assert_eq!(spec.question, "pi is not signed in", "the fact, with no question mark");
            assert_eq!(spec.notes, [SIGN_IN_NOTE.to_string()], "and one line of what to do");
            assert!(spec.rows.is_empty(), "one way is a button and not a row to pick: {spec:?}");
            assert_eq!(send_label(&spec), SIGN_IN);
            assert_eq!(spec.sign_tip.as_deref(), Some("runs pi's own login"), "what the agent says of the way is the tip of its button");
            for width in [410.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let names = names_of(&boxes, 41);
                for wanted in ["chat-ask-41-0", "chat-ask-41-details"] {
                    assert!(drawn(&names, wanted), "at {width}: {wanted} is drawn: {names:?}");
                }
                // `chat-ask-41-1` was the button `Not now` (his A710 took it away: leaving is Escape).
                for unwanted in ["chat-ask-41-1", "chat-ask-41-0-badge", "chat-ask-41-skip", "chat-ask-41-code", "chat-ask-41-details-lines", "chat-ask-41-other", "chat-ask-41-field"] {
                    assert!(!drawn(&names, unwanted), "at {width}: {unwanted} is not drawn: {names:?}");
                }
            }
            // `Details` opens what the agent said, as plain lines; it is never the sunken block that a command is.
            click_named(window, cx, "chat-ask-41-details");
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let names = names_of(&drawn_at(window, cx, 700.0), 41);
            assert!(drawn(&names, "chat-ask-41-details-lines"), "Details opens the agent's words: {names:?}");
            assert!(!drawn(&names, "chat-ask-41-code"), "and they are no block: {names:?}");
        })
        .unwrap();
}

/// What a press on a button of a sign-in card tells the agent.
fn pressed(cx: &mut TestAppContext, ways: &[(&str, &str)], name: &'static str) -> Vec<chat::Input> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(43, "pi", ways)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let _ = drawn_at(window, cx, 700.0);
            forget_told();
            click_named(window, cx, name);
            let told = said_so();
            forget_told();
            told
        })
        .unwrap()
}

#[gpui_kit::test]
fn sign_in_chooses_the_one_way(cx: &mut TestAppContext) {
    assert_eq!(pressed(cx, &ONE_WAY, "chat-ask-43-0"), [chat::Input::Answer { ask: 43, choice: Some(0) }], "Sign in is the way");
}

/// What a press of Escape on the card of a sign-in tells the agent.
fn escaped(cx: &mut TestAppContext, ways: &[(&str, &str)], id: u64) -> Vec<chat::Input> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(id, "pi", ways)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let _ = drawn_at(window, cx, 700.0);
            forget_told();
            let key = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("escape").expect("a key"), is_held: false, prefer_character_input: false };
            assert!(view.update(cx, |view, cx| view.ask_key(&key, window, cx)), "the card takes Escape");
            let told = said_so();
            forget_told();
            told
        })
        .unwrap()
}

#[gpui_kit::test]
fn escape_leaves_a_sign_in_and_chooses_no_way(cx: &mut TestAppContext) {
    assert_eq!(escaped(cx, &ONE_WAY, 43), [chat::Input::Answer { ask: 43, choice: None }], "Escape is no way: the engine ends the sign-in on none");
}

#[gpui_kit::test]
fn a_sign_in_with_several_ways_keeps_its_rows_and_has_no_button_to_give_it_up(cx: &mut TestAppContext) {
    let ways = [("Sign in with a browser", "opens a page to sign in"), ("Sign in in a terminal", "runs pi's own login")];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(42, "pi", &ways)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let (ask, ix) = view.read(cx).ask_now(cx).expect("the card that asks");
            let spec = view.read(cx).ask_spec(&ask, ix, cx);
            assert_eq!(spec.rows.len(), 2, "{spec:?}");
            assert_eq!(spec.rows[1].label, "Sign in in a terminal", "the way that is a command is worded as what a person does");
            assert_eq!(spec.rows[1].note.as_deref(), Some("runs pi's own login"), "and what the agent says of it is under it");
            assert!(spec.sign_tip.is_none(), "only the one way of a card has a button to tip");
            let names = names_of(&drawn_at(window, cx, 700.0), 42);
            for wanted in ["chat-ask-42-0", "chat-ask-42-1"] {
                assert!(drawn(&names, wanted), "{wanted} is drawn: {names:?}");
            }
            assert!(!drawn(&names, "chat-ask-42-skip"), "the list has no Skip or Not now: leaving is Escape: {names:?}");
            forget_told();
            let key = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("escape").expect("a key"), is_held: false, prefer_character_input: false };
            assert!(view.update(cx, |view, cx| view.ask_key(&key, window, cx)), "the card takes Escape");
            assert_eq!(said_so(), [chat::Input::Answer { ask: 42, choice: None }], "Escape on the list is no way too");
            forget_told();
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_button_of_the_field_is_the_arrow_while_a_sign_in_waits(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(44, "pi", &ONE_WAY)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key("chat-send") && !boxes.contains_key("chat-stop"), "nothing runs while a sign-in waits, so there is nothing to stop");
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_button_of_the_field_is_still_the_square_while_a_question_of_the_agent_waits(cx: &mut TestAppContext) {
    let question = Event::Ask { id: 45, what: AskKind::Question, title: "Which file?".into(), details: vec![], offers: vec!["a.rs".into(), "b.rs".into()], shape: chat::Shape::default() };
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![question]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key("chat-stop"), "a question of the agent's own stops where it was: its turn waits for the answer");
        })
        .unwrap();
}
