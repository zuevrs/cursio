//! A card that asks for a secret (`build151` t2, b871): its line is masked and as high as any other row for words, a note says where the value goes, and the
//! value that is typed is in the field and in the one message to the agent and in no box, no description of the screen and no row. The hostile test is one
//! distinctive string that is searched for in every place of the window that can be reached. No agent runs: the window is told by hand what the program would
//! tell it, and what it says back is read from `said_so`.

use super::*;
use crate::chat::{AskKind, KEPT_PRIVATE};
use crate::chat_ui::ask_card::SECRET_NOTE;

/// A value that nothing else in a Thread looks like.
const SECRET: &str = "ghp_Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5";

/// Whether neither the value nor six letters of it that run together are in `text`: a copy that is cut short or drawn in pieces still holds one.
fn holds_none_of_it(text: &str) -> bool {
    !text.contains(SECRET) && (0..=SECRET.len() - 6).all(|at| !text.contains(&SECRET[at..at + 6]))
}

/// A question that is one line to write, secret or not.
fn asks(id: u64, title: &str, secret: bool) -> Event {
    Event::Ask {
        id,
        what: AskKind::Question,
        title: title.into(),
        details: vec![],
        offers: vec![],
        shape: chat::Shape { free: Some("Type the answer\u{2026}".into()), secret, ..chat::Shape::default() },
    }
}

fn at_work() -> Event {
    Event::Working { doing: Some("thinking".into()), secs: 0 }
}

/// What the window is told when the program has taken an answer.
fn answered(id: u64, label: &str) -> Event {
    Event::Answered { id, label: Some(label.into()), ok: true }
}

#[gpui_kit::test]
fn a_card_that_asks_for_a_secret_has_a_masked_line_as_high_as_the_plain_one_and_a_note_under_its_question(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![at_work(), asks(31, "What is your name?", false)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let mut plain = Vec::new();
            for width in [410.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                plain.push((boxes["chat-ask-31-field"], boxes["chat-ask-31-other"]));
            }
            assert!(!view.read(cx).ask.field.read(cx).is_secret(), "a plain question has the plain line");
            // The next question asks for a secret.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[answered(31, "Ann"), asks(32, "Enter your GitHub token", true)], cx);
                cx.notify();
            });
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            for (n, width) in [410.0, 700.0].into_iter().enumerate() {
                let boxes = drawn_at(window, cx, width);
                assert!(view.read(cx).ask.field.read(cx).is_secret(), "at {width}: the line that hides what is typed");
                let (field, row) = (boxes["chat-ask-32-field"], boxes["chat-ask-32-other"]);
                assert!((field.3 - plain[n].0.3).abs() <= 0.5, "at {width}: the masked line is as high as the plain one: {field:?} {:?}", plain[n].0);
                assert!((row.3 - plain[n].1.3).abs() <= 0.5, "at {width}: the row is as high as any other row for words: {row:?} {:?}", plain[n].1);
                assert!((row.2 - plain[n].1.2).abs() <= 0.5, "at {width}: and as wide");
            }
            let (ask, ix) = view.read(cx).ask_now(cx).expect("the question that asks");
            let spec = view.read(cx).ask_spec(&ask, ix, cx);
            assert!(spec.secret && spec.notes.last().map(String::as_str) == Some(SECRET_NOTE), "the note says where the value goes: {spec:?}");
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_secret_that_is_typed_is_in_the_field_and_in_the_one_message_to_the_agent_and_in_nothing_else_the_window_can_reach(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![at_work(), asks(31, "Enter your GitHub token", true)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            // The line is drawn before it is typed in, as it is for a hand.
            let _ = drawn_at(window, cx, 700.0);
            assert!(view.read(cx).ask.field.read(cx).focus.is_focused(window), "a line and nothing else takes the keyboard into itself");
            window.input(SECRET, cx);
        })
        .unwrap();
    // A line has what is typed in it when the update that typed it is over, as the tests of the plain field read it too.
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_at(window, cx, 700.0);
            assert_eq!(view.read(cx).ask.field.read(cx).text(), SECRET, "the field has it: it is what is sent");

            // What a screen reader and a script's dump are told: the line is observed, and does not report its value.
            let line = window.try_find("chat-ask-secret").expect("the masked line is observed");
            assert_eq!(line.value(), None, "a masked line does not report its value");
            assert!(holds_none_of_it(&crate::probe::all()), "what a script's dump says");
            assert!(boxes.keys().all(|name| holds_none_of_it(name)), "the names of the boxes");
            let (ask, ix) = view.read(cx).ask_now(cx).expect("the question that asks");
            let spec = view.read(cx).ask_spec(&ask, ix, cx);
            assert!(holds_none_of_it(&format!("{spec:?}")), "the card's spec");
            assert!(holds_none_of_it(&format!("{:?}", view.read(cx).ask.draft)), "what the card keeps between frames");
            assert!(holds_none_of_it(&view.read(cx).draft(cx)), "the field of the message to the agent");

            // It is said to the agent once, in the answer, and nothing else that the window says holds a piece of it.
            forget_told();
            click_named(window, cx, "chat-ask-31-send");
            let told = said_so();
            let holding: Vec<&chat::Input> = told.iter().filter(|input| !holds_none_of_it(&format!("{input:?}"))).collect();
            assert!(matches!(holding.as_slice(), [chat::Input::Reply { ask: 31, text }] if text == SECRET), "one answer holds it and nothing else said does: {told:?}");
            forget_told();
        })
        .unwrap();
    handle
        .update(cx, |_, window, cx| {
            // The program takes it and says that it was answered in private: no row has the value, and the field is wiped and plain again.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[answered(31, KEPT_PRIVATE), Event::Started, at_work()], cx);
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

#[gpui_kit::test]
fn what_is_typed_in_one_line_is_not_carried_to_the_other_and_a_paste_keeps_no_break_at_its_end(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![at_work(), asks(31, "What is your name?", false)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            view.update(cx, |view, cx| view.ask.field.update(cx, |field, cx| field.type_text("Ann", window, cx)));
            assert_eq!(view.read(cx).ask.field.read(cx).text(), "Ann");
            // A question that asks for a secret comes: it starts from nothing, and a copy that ends in a break is one line.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[answered(31, "Ann"), asks(32, "Enter your GitHub token", true)], cx);
                cx.notify();
            });
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            assert_eq!(view.read(cx).ask.field.read(cx).text(), "", "the name is not in the line that hides");
            view.update(cx, |view, cx| view.ask.field.update(cx, |field, cx| field.type_text(&format!("{SECRET}\n"), window, cx)));
            assert_eq!(view.read(cx).ask.field.read(cx).text(), SECRET, "one line, with no break at its end");
            // A plain question comes after it: the secret is not in the plain line.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[answered(32, KEPT_PRIVATE), asks(33, "What is your name?", false)], cx);
                cx.notify();
            });
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let field = view.read(cx).ask.field.read(cx);
            assert_eq!((field.text(), field.is_secret()), ("", false), "the plain line starts from nothing");
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_secret_that_is_pasted_with_the_line_end_of_the_file_it_was_copied_from_is_the_secret_and_nothing_more(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), asks(31, "Enter your GitHub token", true)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            let _ = drawn_at(window, cx, 700.0);
            assert!(view.read(cx).ask.field.read(cx).focus.is_focused(window), "the masked line has the keyboard");
        })
        .unwrap();
    for (name, pasted) in [("a Windows line end", format!("{SECRET}\r\n")), ("a line end", format!("{SECRET}\n")), ("a Mac line end of old", format!("{SECRET}\r"))] {
        handle
            .update(cx, |_, window, cx| {
                view.update(cx, |view, cx| view.ask.field.update(cx, |field, cx| field.fill("", window, cx)));
                cx.write_to_clipboard(ClipboardItem::new_string(pasted.clone()));
                window.press(&crate::testkit::chords::secondary("v"), cx);
            })
            .unwrap();
        handle
            .update(cx, |_, window, cx| {
                let _ = drawn_at(window, cx, 700.0);
                assert_eq!(view.read(cx).ask.field.read(cx).text(), SECRET, "{name}: the secret that was pasted has no break after it");
            })
            .unwrap();
    }
}
