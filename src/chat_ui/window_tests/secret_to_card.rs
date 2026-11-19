//! A card that asks for a secret that Cursio writes to a file itself (`request_secret`, `Shape::path`, b2752), as the window draws it: the line hides what is
//! typed, its question is the name of the variable and its head says who asks and why, and the note under it says which file the line goes to and that the agent is
//! not shown it. What is typed is in the line and in the one message that the window sends, and in no box, no dump of the screen and no row. No agent runs: the
//! window is told by hand what the program would tell it, and what it says back is read from `said_so`.

use super::*;
use crate::chat::{AskKind, KEPT_PRIVATE};

/// A value that nothing else in a Thread looks like. It is made up for this file.
const SECRET: &str = "sk-test-Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5";

/// Whether neither the value nor six letters of it that run together are in `text`.
fn holds_none_of_it(text: &str) -> bool {
    !text.contains(SECRET) && (0..=SECRET.len() - 6).all(|at| !text.contains(&SECRET[at..at + 6]))
}

/// The card of one name of a request for two: a line to write that goes to `file`.
fn asks_to_write(id: u64, name: &str, file: &str, at: usize) -> Event {
    Event::Ask {
        id,
        what: AskKind::Question,
        title: name.into(),
        details: vec![],
        offers: vec![],
        shape: chat::Shape {
            head: Some("dsh asks for a secret: to run the integration tests".into()),
            step: Some((at, 2)),
            free: Some("Type the answer\u{2026}".into()),
            secret: true,
            path: Some(file.into()),
            ..chat::Shape::default()
        },
    }
}

fn at_work() -> Event {
    Event::Working { doing: Some("thinking".into()), secs: 0 }
}

fn answered(id: u64, label: &str) -> Event {
    Event::Answered { id, label: Some(label.into()), ok: true }
}

#[gpui_kit::test]
fn a_card_of_a_secret_that_is_written_to_a_file_hides_the_line_and_says_where_it_goes_and_who_asks(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![at_work(), asks_to_write(41, "OPENAI_API_KEY", ".env", 0)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key("chat-ask-41-field"), "the line to write is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
            assert!(view.read(cx).ask.field.read(cx).is_secret(), "the line hides what is typed");
            let (ask, ix) = view.read(cx).ask_now(cx).expect("the question that asks");
            let spec = view.read(cx).ask_spec(&ask, ix, cx);
            assert!(spec.secret, "{spec:?}");
            assert_eq!(spec.question, "OPENAI_API_KEY", "the question is the name of the variable");
            assert_eq!(spec.title.as_deref(), Some("dsh asks for a secret: to run the integration tests"), "who asks, and what for");
            assert_eq!(
                spec.notes.last().map(String::as_str),
                Some("What you type is written to .env in this folder. The agent is not shown it."),
                "the note says where the value goes, in the place of the words of a secret that goes to the agent: {spec:?}"
            );
            // The next name is asked after the first is answered, on a card of its own that says the same.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[answered(41, KEPT_PRIVATE), asks_to_write(42, "STRIPE_KEY", ".env", 1)], cx);
                cx.notify();
            });
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let _ = drawn_at(window, cx, 700.0);
            let (ask, ix) = view.read(cx).ask_now(cx).expect("the next question");
            let spec = view.read(cx).ask_spec(&ask, ix, cx);
            assert!(spec.secret && spec.question == "STRIPE_KEY", "{spec:?}");
            assert_eq!(spec.notes.last().map(String::as_str), Some("What you type is written to .env in this folder. The agent is not shown it."));
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_value_typed_for_a_secret_that_is_written_to_a_file_is_in_the_line_and_in_the_one_answer_and_in_nothing_else_the_window_can_reach(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![at_work(), asks_to_write(43, "OPENAI_API_KEY", ".env", 0)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            let _ = drawn_at(window, cx, 700.0);
            window.input(SECRET, cx);
        })
        .unwrap();
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_at(window, cx, 700.0);
            assert_eq!(view.read(cx).ask.field.read(cx).text(), SECRET, "the field has it: it is what is sent");
            let line = window.try_find("chat-ask-secret").expect("the masked line is observed");
            assert_eq!(line.value(), None, "a masked line does not report its value");
            assert!(holds_none_of_it(&crate::probe::all()), "what a script's dump says");
            assert!(boxes.keys().all(|name| holds_none_of_it(name)), "the names of the boxes");
            let (ask, ix) = view.read(cx).ask_now(cx).expect("the question that asks");
            let spec = view.read(cx).ask_spec(&ask, ix, cx);
            assert!(holds_none_of_it(&format!("{spec:?}")), "the card's spec");
            assert!(holds_none_of_it(&format!("{:?}", view.read(cx).ask.draft)), "what the card keeps between frames");
            // It is said once, as the answer to this card, and nothing else that the window says holds a piece of it.
            forget_told();
            click_named(window, cx, "chat-ask-43-send");
            let told = said_so();
            let holding: Vec<&chat::Input> = told.iter().filter(|input| !holds_none_of_it(&format!("{input:?}"))).collect();
            assert!(matches!(holding.as_slice(), [chat::Input::Reply { ask: 43, text }] if text == SECRET), "one answer holds it and nothing else said does: {told:?}");
            forget_told();
        })
        .unwrap();
    handle
        .update(cx, |_, window, cx| {
            // The program takes it and says that it was answered in private: no row has the value, and the line is wiped and plain again.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[answered(43, KEPT_PRIVATE), Event::Started, at_work()], cx);
                cx.notify();
            });
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let _ = drawn_at(window, cx, 700.0);
            let (rows, described, label) = {
                let log = terminal.read(cx).chat().expect("a conversation");
                let label = log.items.iter().find_map(|item| match item {
                    chat::Item::Ask(ask) => ask.answer.as_ref().and_then(|answer| answer.label.clone()),
                    _ => None,
                });
                (format!("{:?}", log.items), log.describe().join("\n"), label)
            };
            assert_eq!(label.as_deref(), Some(KEPT_PRIVATE), "the row that stays says that it was answered in private");
            assert!(holds_none_of_it(&rows), "the rows of the Thread");
            assert!(holds_none_of_it(&described), "what the harness describes of the Thread");
            assert!(holds_none_of_it(&crate::probe::all()), "what a script's dump says, after");
            let field = view.read(cx).ask.field.read(cx);
            assert_eq!((field.text(), field.is_secret()), ("", false), "the line is wiped and the plain one is back");
        })
        .unwrap();
}
