//! A message that the line lost after the field had let go of it comes back by hand: the Up arrow in an empty field puts its words and its files on the field again, never while something is
//! written there, and nothing is sent until Return is pressed. The pane of these windows has no server that says what became of a message, so what the line would say is handed to the
//! pane by the test (`Terminal::hears_the_line_say`) for the message that the pane follows (`sends_for_test`). What the line says is proved apart, in `session_sends_wire_tests` and in
//! `terminal::sends`.

use std::cell::Cell;
use std::rc::Rc;

use super::link_rule;
use super::*;
use crate::chat;
use crate::session::{Attempt, Outcome};

fn paths(files: &[&PathBuf]) -> Vec<String> {
    files.iter().map(|file| file.to_str().unwrap().to_string()).collect()
}

/// Puts `files` on the field of `view`, writes `words` in it and sends them, as a person does.
pub(super) fn send_with(view: &mut ChatView, words: &str, files: &[&PathBuf], window: &mut Window, cx: &mut Context<ChatView>) {
    view.attach(&files.iter().map(|file| (*file).clone()).collect::<Vec<_>>(), cx);
    view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
    view.send(window, cx);
    assert_eq!((view.draft(cx).as_str(), view.attached()), ("", Vec::<String>::new()), "what was sent has left the field");
}

/// How many messages the window said to the agent since `forget_told`.
pub(super) fn said_count() -> usize {
    said_so().iter().filter(|input| matches!(input, chat::Input::Say { .. })).count()
}

/// The messages that the pane follows, oldest first.
pub(super) fn followed(terminal: &Entity<Terminal>, cx: &App) -> Vec<Attempt> {
    terminal.read(cx).sends_for_test().attempts()
}

/// What the line says became of the message of `attempt`.
pub(super) fn line_says(terminal: &Entity<Terminal>, attempt: Attempt, outcome: Outcome, cx: &mut App) {
    terminal.update(cx, |terminal, cx| terminal.hears_the_line_say(attempt, outcome, cx));
}

/// The quiet notes that the Thread holds, in order: what the window said of the line.
pub(super) fn quiet_notes(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, bad: false } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Every note that the Thread holds, quiet or red.
pub(super) fn all_notes(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn a_message_that_the_server_read_says_nothing_and_leaves_the_arrow_to_the_history(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| send_with(view, "all is well", &[], window, cx));
        let tries = followed(&terminal, cx);
        assert_eq!(tries.len(), 1, "the message that was sent is followed");
        line_says(&terminal, tries[0], Outcome::Heard, cx);
        assert!(all_notes(&terminal, cx).is_empty(), "a message that arrived is told of by nobody");
        assert!(!terminal.read(cx).has_lost_send());
        assert!(followed(&terminal, cx).is_empty(), "and the pane has let go of it");
        view.update(cx, |view, cx| {
            assert!(view.recall_step(true, window, cx), "the arrow is the history's");
            assert_eq!(view.draft(cx), "all is well");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_never_left_comes_back_with_its_files_by_the_arrow_and_is_not_sent_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let (shot, note) = (a_file("lost-shot.png"), a_file("lost-note.md"));
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        view.update(cx, |view, cx| send_with(view, "what is in these", &[&shot, &note], window, cx));
        assert_eq!(said_count(), 1, "the message was said once");
        let tries = followed(&terminal, cx);
        line_says(&terminal, tries[0], Outcome::NotSent, cx);
        let told = quiet_notes(&terminal, cx);
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].starts_with("Not sent"), "it says that the message did not leave: {told:?}");
        // What the line says again is not told again, and what it says after is not another word.
        line_says(&terminal, tries[0], Outcome::NotSent, cx);
        line_says(&terminal, tries[0], Outcome::Unsure, cx);
        assert_eq!(quiet_notes(&terminal, cx).len(), 1);
        view.update(cx, |view, cx| {
            assert!(view.recall_step(true, window, cx));
            assert_eq!(view.draft(cx), "what is in these");
            assert_eq!(view.attached(), paths(&[&shot, &note]), "the files come back with the words, in the order that they went");
        });
        assert_eq!(said_count(), 1, "coming back is not sending: nothing was said to the agent for it");
        assert!(!terminal.read(cx).has_lost_send(), "and a message comes back once");
        view.update(cx, |view, cx| assert!(!view.recall_step(true, window, cx), "the field holds it now, and the arrow is the editor's"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_may_not_have_arrived_is_told_in_its_own_words_and_comes_back_too(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let shot = a_file("lost-maybe.png");
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        view.update(cx, |view, cx| send_with(view, "did you get this", &[&shot], window, cx));
        let tries = followed(&terminal, cx);
        line_says(&terminal, tries[0], Outcome::Unsure, cx);
        let told = quiet_notes(&terminal, cx);
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].starts_with("May not have arrived"), "it does not say that the message was not sent, for it may have been: {told:?}");
        view.update(cx, |view, cx| {
            assert!(view.recall_step(true, window, cx));
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("did you get this", paths(&[&shot])));
        });
        assert_eq!(said_count(), 1, "it is not said again by the window: only the person can");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_was_written_after_keeps_the_arrow_and_the_lost_message_waits_for_an_empty_field(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let (lost, own) = (a_file("lost-first.txt"), a_file("lost-own.txt"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| send_with(view, "the one that was lost", &[&lost], window, cx));
        let tries = followed(&terminal, cx);
        line_says(&terminal, tries[0], Outcome::NotSent, cx);
        // A different draft is written, with a file of its own.
        view.update(cx, |view, cx| {
            view.attach(&[own.clone()], cx);
            view.composer.update(cx, |input, cx| input.set_value("a different draft", window, cx));
            assert!(!view.recall_step(true, window, cx), "the arrow is the editor's in a field that holds words");
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("a different draft", paths(&[&own])), "the draft is as it was");
        });
        assert!(terminal.read(cx).has_lost_send(), "and the lost message waits");
        // The draft is taken off the field, with its file: the field is empty, and the lost message comes back.
        view.update(cx, |view, cx| {
            view.clear_field(window, cx);
            view.detach(0, cx);
            assert!(view.recall_step(true, window, cx), "the field is empty: it comes back");
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("the one that was lost", paths(&[&lost])));
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn two_messages_of_the_same_words_are_two_and_each_comes_back_with_its_own_file(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let (first, second) = (a_file("lost-twin-a.png"), a_file("lost-twin-b.png"));
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        view.update(cx, |view, cx| {
            send_with(view, "same words", &[&first], window, cx);
            send_with(view, "same words", &[&second], window, cx);
        });
        let tries = followed(&terminal, cx);
        assert_eq!(tries.len(), 2, "two messages of the same words are two");
        assert_ne!(tries[0], tries[1]);
        line_says(&terminal, tries[0], Outcome::Unsure, cx);
        line_says(&terminal, tries[1], Outcome::NotSent, cx);
        let told = quiet_notes(&terminal, cx);
        assert_eq!(told.len(), 2, "each is told for itself: {told:?}");
        assert!(told[0].starts_with("May not have arrived") && told[1].starts_with("Not sent"), "{told:?}");
        // Then a different draft is written: it keeps its field and its arrow.
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("something else entirely", window, cx));
            assert!(!view.recall_step(true, window, cx));
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("something else entirely", Vec::<String>::new()));
        });
        assert!(terminal.read(cx).has_lost_send());
        // The field is emptied, and the one that was lost first comes back with its own file; then the other, with its own.
        view.update(cx, |view, cx| {
            view.clear_field(window, cx);
            assert!(view.recall_step(true, window, cx));
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("same words", paths(&[&first])));
            view.clear_field(window, cx);
            view.detach(0, cx);
            assert!(view.recall_step(true, window, cx));
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("same words", paths(&[&second])), "the second has its own file and not the first's");
        });
        assert!(!terminal.read(cx).has_lost_send());
        assert_eq!(said_count(), 2, "nothing was said again by the window");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_file_that_is_gone_when_the_message_comes_back_is_said_and_the_words_come_without_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let (kept, gone) = (a_file("lost-kept.txt"), a_file("lost-gone.txt"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| send_with(view, "both of these", &[&kept, &gone], window, cx));
        let tries = followed(&terminal, cx);
        line_says(&terminal, tries[0], Outcome::Unsure, cx);
        std::fs::remove_file(&gone).unwrap();
        view.update(cx, |view, cx| {
            assert!(view.recall_step(true, window, cx));
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("both of these", paths(&[&kept])), "the words and the file that is there come back");
        });
        let told = all_notes(&terminal, cx);
        assert!(told.iter().any(|note| note.contains("lost-gone.txt") && note.contains("was not attached")), "the file that is gone is named: {told:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_note_stands_once_when_the_thread_is_told_again_after_the_line_is_mended(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| send_with(view, "wait for me", &[], window, cx));
        let tries = followed(&terminal, cx);
        line_says(&terminal, tries[0], Outcome::NotSent, cx);
        assert_eq!(quiet_notes(&terminal, cx).len(), 1);
        // The window finds its line again and the session tells the conversation from the beginning (`Event::Reset`).
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }], cx)
        });
        let told = quiet_notes(&terminal, cx);
        assert_eq!(told.len(), 1, "the note that said it is not wiped with the rows, and not told twice: {told:?}");
        assert!(terminal.read(cx).has_lost_send(), "and the message is still there to be brought back");
        view.update(cx, |view, cx| {
            assert!(view.recall_step(true, window, cx));
            assert_eq!(view.draft(cx), "wait for me");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_send_that_the_link_refused_keeps_its_words_and_files_and_is_no_lost_message_and_the_press_after_it_is_followed_alone(cx: &mut TestAppContext) {
    // A session that is let go of, and a link that takes a command only while the switch is set: a person sees the same of a link that is down or being mended.
    let (_guard, handle, terminal, view) = chat_window(cx, false, Vec::new());
    let link = Rc::new(Cell::new(false));
    let rule = Rc::clone(&link);
    let _link = link_rule::follow(move |_| rule.get());
    let shot = a_file("refused-shot.png");
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&shot), cx);
            view.composer.update(cx, |input, cx| input.set_value("is anyone there", window, cx));
            view.send(window, cx);
            assert_eq!(said_count(), 1, "it was told, and the link did not take it");
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("is anyone there", paths(&[&shot])), "the words and the file stay where they are");
        });
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "the Thread says that it did not go, as it always did");
        assert!(followed(&terminal, cx).is_empty(), "a message that stayed in the field was never given to the line: there is nothing to follow");
        assert!(!terminal.read(cx).has_lost_send());
        // The link is back: the press after it tells the message once, and the line follows that one only.
        link.set(true);
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_count(), 1, "told once");
        let tries = followed(&terminal, cx);
        assert_eq!(tries.len(), 1, "and followed once");
        line_says(&terminal, tries[0], Outcome::Unsure, cx);
        view.update(cx, |view, cx| {
            assert!(view.recall_step(true, window, cx));
            assert_eq!((view.draft(cx).as_str(), view.attached()), ("is anyone there", paths(&[&shot])), "and it comes back once, with its file, when the line loses it");
        });
        assert!(!terminal.read(cx).has_lost_send());
    })
    .unwrap();
}
