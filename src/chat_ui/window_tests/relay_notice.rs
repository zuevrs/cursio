//! What a Thread shows when a worker on another Computer asks while the person is at it: the line that the Manager is typed (`dispatch::words::notice`) comes to the Thread as a message
//! from outside. Behind a turn that goes on it waits in the strip of the card of the chip `Queue`, as every message does that has to wait, and is a row of the conversation once the turn that takes it begins;
//! and a message that the person has taken back to change keeps its place among those that wait while it comes. No agent runs: the program of the pane is told by hand.

use super::edit_and_revert::drawn_at;
use super::held_messages::hear;
use super::*;
use crate::chat::{Event, How, Input};

const NOTICE: &str = "[cursio] Worker w on devbox (pane 12 there, which is not a pane of this computer) is waiting for an answer: Which branch?";

fn user(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

/// The line of the Manager as the Thread's program tells it when it was typed during a turn: it waits.
fn noticed() -> Event {
    user(NOTICE, true)
}

/// A turn at work.
fn running() -> Vec<Event> {
    vec![user("Running turn", false), Event::Working { doing: Some("Inspecting".into()), secs: 3 }]
}

/// The field has these words in it, and its flag of being empty is set as its change would set it.
fn write(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, words: &str) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
        view.empty = words.trim().is_empty();
    });
}

#[gpui_kit::test]
fn a_notice_that_comes_during_a_turn_waits_in_the_strip_and_is_a_row_of_the_conversation_once_its_turn_begins(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, running());
    hear(cx, handle, &terminal, vec![noticed()]);
    cx.update_window(handle, |_, window, cx| {
        let waiting = drawn_with_card(window, cx, &view, "chat-foot-chip-queue", 900.0);
        assert!(waiting.contains_key("chat-queued-strip") && waiting.contains_key("chat-queued-row-0"), "it waits in the strip: {:?}", names_with(&waiting, "chat-queued"));
        let log = terminal.read(cx).chat().expect("a conversation");
        assert!(matches!(log.items.last(), Some(Item::User { queued: true, text, .. }) if text == NOTICE), "queued: the agent does not have it yet");
    })
    .unwrap();
    // The turn ends, and the turn that takes the line begins: the Manager's agent has it.
    hear(cx, handle, &terminal, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }, Event::Started]);
    cx.update_window(handle, |_, window, cx| {
        let taken = drawn_at(window, cx, 900.0);
        assert!(!taken.contains_key("chat-queued-strip"), "nothing waits any more: {:?}", names_with(&taken, "chat-queued"));
        let log = terminal.read(cx).chat().expect("a conversation");
        let last = log.items.iter().rev().find(|item| matches!(item, Item::User { .. }));
        assert!(matches!(last, Some(Item::User { queued: false, text, .. }) if text == NOTICE), "received: a message of the conversation");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_notice_that_comes_while_a_message_that_waited_is_changed_stands_last_and_the_message_goes_back_where_it_stood(cx: &mut TestAppContext) {
    let mut said = running();
    said.extend([user("one", true), user("two", true), user("three", true)]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), Vec::new(), window, cx));
        write(window, cx, &view, "two, changed");
        assert!(view.read(cx).editing_what_was_said());
    })
    .unwrap();
    // The question of the worker comes to the Thread meanwhile, and waits behind what waits.
    hear(cx, handle, &terminal, vec![noticed()]);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).editing_what_was_said(), "the person is still changing the message");
        assert_eq!(view.read(cx).draft(cx), "two, changed", "and the words in the field are the person's own");
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        // `one`, `three` and the line wait: the changed message is told last of the four and moved to the place that it had, past the line and `three`.
        assert_eq!(
            said_so(),
            vec![
                Input::Say { text: "two, changed".into(), files: Vec::new() },
                Input::QueueMove { from: 3, to: 2, text: Some("two, changed".into()) },
                Input::QueueMove { from: 2, to: 1, text: Some("two, changed".into()) }
            ]
        );
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "", "the field is empty, as after any send");
    })
    .unwrap();
}
