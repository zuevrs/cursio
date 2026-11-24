//! Enter on a line that waits for the agent to come up (`held`), with the keyboard among the lines that wait (`queue_walk`): such a line has no turn to be put before, so it cannot be said now,
//! and the key answers what the line waits for instead of doing nothing at all; the line is not told early, and it goes, once, when the agent is up.

use super::held_messages::{hear, on_its_way, say, told_words, up};
use super::*;

/// The window of a Thread whose agent is on its way up, with two things said before it: the first is a row of the conversation, the second waits in the card of the queue. The keyboard is in
/// the field.
fn waiting_for_the_agent(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    cx.update(crate::app::bind_keys);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        drawn_at(window, cx, 900.0);
        say(&view, "the first", window, cx);
        say(&view, "the second", window, cx);
        window.focus(&field, cx);
        drawn_again(window, cx);
    })
    .unwrap();
    (guard, handle, terminal, view)
}

/// A key, and the frames that follow it.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        drawn_again(window, cx)
    })
    .unwrap()
}

/// The words that the Thread says quietly of its own, in order.
fn notes(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| {
        terminal
            .read(cx)
            .chat()
            .map(|log| {
                log.items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Note { text, bad: false } => Some(text.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

#[gpui_kit::test]
fn enter_on_a_line_that_waits_for_the_agent_answers_what_it_waits_for_and_the_line_goes_once_when_the_agent_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = waiting_for_the_agent(cx);
    assert_eq!(cx.update(|cx| view.read(cx).held_words()), ["the first", "the second"], "both wait for the agent");

    let walking = press(cx, handle, "up");
    assert!(walking.contains_key("chat-queue-lit"), "Up lights the line that waits, the keyboard is among the lines: {:?}", names_with(&walking, "chat-queue"));
    let before = notes(cx, &terminal);
    forget_told();
    press(cx, handle, "enter");
    let after = notes(cx, &terminal);
    assert_eq!(after.len(), before.len() + 1, "Enter on a line that cannot be said yet leaves an answer in the Thread: {after:?}");
    assert!(said_so().is_empty() && told_words().is_empty(), "and tells the program nothing: {:?}", said_so());
    assert_eq!(cx.update(|cx| view.read(cx).held_words()), ["the first", "the second"], "the line is where it was");

    hear(cx, handle, &terminal, vec![up()]);
    assert_eq!(told_words(), ["the first", "the second"], "it goes, with what was said before it, once and in order, when the agent is up");
}
