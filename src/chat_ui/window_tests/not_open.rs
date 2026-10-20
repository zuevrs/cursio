//! Enter in the field of a Thread that did not open. The field takes what is typed and keeps it (`dead_ends.rs`), so Enter has to say where it
//! went: one grey line under the buttons of the card, said once however often Enter is pressed, and only when something was written.

use super::*;
use crate::chat::Event;
use crate::chat_states::NOT_SENT_NOT_OPEN;

/// A Thread whose session did not open: not ready, over, with the program's own words for why.
fn failed_to_open() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: Some("sess-9".into()) },
        Event::Note { text: "no session: Internal error (the session is gone)".into(), bad: true },
        Event::Over,
    ]
}

/// How many times the Thread says that it is not open.
fn said(terminal: &Entity<Terminal>, cx: &App) -> usize {
    terminal.read(cx).chat().map_or(0, |log| log.items.iter().filter(|item| matches!(item, Item::Note { text, bad: true } if text == NOT_SENT_NOT_OPEN)).count())
}

#[gpui_kit::test]
fn enter_with_something_written_in_a_thread_that_did_not_open_says_why_once_and_keeps_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&failed_to_open(), cx)));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // Nothing is written: Enter has nothing to refuse, and says nothing.
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said(&terminal, cx), 0, "an empty field says nothing");
        for _ in 0..3 {
            view.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| input.set_value("please carry on", window, cx));
                view.empty = false;
                view.send(window, cx);
            });
        }
        assert_eq!(said(&terminal, cx), 1, "Enter said it, and said it once however often it was pressed");
        assert_eq!(view.read(cx).draft(cx), "please carry on", "and the words are where they were");
        window.render_frame(cx);
        let drawn = frames_of(window, cx);
        assert!(drawn.contains_key("chat-state-refusal"), "the line is under the buttons of the card: {:?}", drawn.keys().filter(|name| name.starts_with("chat-state")).collect::<Vec<_>>());
        assert!(drawn.contains_key("chat-state-reason"), "and the card still gives the program's reason, not this line");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_is_open_or_still_coming_says_nothing_of_the_kind(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // A Thread that is still opening is not one that failed to: the card is the loading one, and no Try again is above.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Reset, Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: Some("sess-9".into()) }], cx)
        })
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("please carry on", window, cx));
            view.empty = false;
            view.send(window, cx);
        });
        assert_eq!(said(&terminal, cx), 0, "a Thread that is coming has no failed card to point at");
    })
    .unwrap();
}
