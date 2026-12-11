//! A question that went away while the words of its answer were being written (b2079): the agent took it back, the turn was ended or the
//! window was told it was answered elsewhere. Until now the card went and its field was wiped; now one quiet line stands over the Thread's
//! field with the words kept and two buttons. `Restore answer` puts the words into the field and sends nothing, `Dismiss` lets them go.
//! Never for a secret, never after the person's own Stop or own answer, and never when there were no words.

use super::ask_attach::{asked, file_of, question};
use super::*;
use crate::chat_ui::ask_card::Act;

/// Words typed in the row for words of the card that is up, as the input method types them.
fn type_into_card(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask.field.update(cx, |field, cx| field.type_text(words, window, cx)));
    })
    .unwrap();
}

/// The agent lets the question go unanswered (its turn went on or it ended): the window is told and the card is synced.
fn goes_away(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Answered { id: 31, label: None, ok: false }], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_that_goes_away_gives_the_words_back_in_one_quiet_line_and_restore_puts_them_in_the_field_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "fast enough for us");
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-ask-lost"), "the line that says the question is gone: {:?}", names_with(&boxes, "chat-ask"));
        assert!(boxes.contains_key("chat-ask-lost-restore"), "its first button: {:?}", names_with(&boxes, "chat-ask-lost"));
        assert!(boxes.contains_key("chat-ask-lost-dismiss"), "its second button: {:?}", names_with(&boxes, "chat-ask-lost"));
        assert!(!boxes.contains_key("chat-ask-1-0"), "the card itself is gone");
        assert_eq!(view.read(cx).draft(cx), "", "the words are held by the line, not put in the field behind the person's back");
        assert_eq!(view.read(cx).ask.field.read(cx).text(), "", "the card's own field is empty again");
        let line = boxes["chat-ask-lost"];
        let field = boxes["chat-field"];
        assert!(line.1 + line.3 <= field.1 + 1.0, "the line stands over the field: line {line:?}, field {field:?}");
        forget_told();
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "fast enough for us", "the words are in the field");
        assert!(said_so().is_empty(), "nothing was sent: {:?}", said_so());
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-ask-lost"), "the line goes with its button: {:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn dismiss_lets_the_words_go_and_puts_nothing_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "never mind");
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        click_on(window, cx, "chat-ask-lost-dismiss");
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-ask-lost"), "the line is gone: {:?}", names_with(&boxes, "chat-ask"));
        assert_eq!(view.read(cx).draft(cx), "", "and the words with it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_restore_adds_to_words_that_are_in_the_field_already_and_never_drops_them(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "the answer");
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("something else", window, cx)));
        drawn_at(window, cx, 900.0);
        click_on(window, cx, "chat-ask-lost-restore");
        let draft = view.read(cx).draft(cx);
        assert!(draft.contains("something else") && draft.contains("the answer"), "both are in the field: {draft:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_that_went_with_no_words_written_leaves_no_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(!boxes.contains_key("chat-ask-lost"), "nothing to give back: {:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_blank_that_was_typed_is_no_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "   ");
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(!boxes.contains_key("chat-ask-lost"), "{:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_secret_that_was_typed_is_never_given_back(cx: &mut TestAppContext) {
    let secret = Event::Ask {
        id: 31,
        what: AskKind::Question,
        title: "Token for the registry".into(),
        details: vec![],
        offers: vec![],
        shape: chat::Shape { secret: true, free: Some("Token".into()), kept: true, ..chat::Shape::default() },
    };
    let (_guard, handle, terminal, view) = asked(cx, secret);
    type_into_card(cx, handle, &view, "hunter2-not-a-real-one");
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(!boxes.contains_key("chat-ask-lost"), "no line for a secret: {:?}", names_with(&boxes, "chat-ask"));
        assert_eq!(view.read(cx).draft(cx), "", "and none in the field");
        assert_eq!(view.read(cx).ask.field.read(cx).text(), "", "the card's own line is wiped");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_persons_own_stop_gives_nothing_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "half an answer");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.stop_for_test(cx))).unwrap();
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(!boxes.contains_key("chat-ask-lost"), "he stopped it himself: {:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_that_the_person_answered_leaves_no_line_when_the_agent_closes_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "the right one, thanks");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx))).unwrap();
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Answered { id: 31, label: Some("the right one, thanks".into()), ok: true }], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        let boxes = drawn_at(window, cx, 900.0);
        assert!(!boxes.contains_key("chat-ask-lost"), "it was answered: {:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_files_that_went_with_the_words_come_back_on_the_field_with_restore_and_nothing_is_sent(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-lost-files");
    let (first, second) = (file_of(&dir, "left.png", 4), file_of(&dir, "right.png", 8));
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "the left one, as in these two");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.ask_attach(&[first.clone(), second.clone()], cx))).unwrap();
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-ask-lost"), "the line that says the question is gone: {:?}", names_with(&boxes, "chat-ask"));
        assert!(view.read(cx).attached().is_empty(), "the files are held by the line, not put on the field behind the person's back");
        forget_told();
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).draft(cx), "the left one, as in these two", "the words are in the field");
        let want: Vec<String> = [&first, &second].iter().map(|path| path.to_string_lossy().into_owned()).collect();
        assert_eq!(view.read(cx).attached(), want, "and the files are on the field, in the order they were attached");
        assert!(said_so().is_empty(), "nothing was sent: {:?}", said_so());
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-ask-lost"), "the line goes with its button: {:?}", names_with(&boxes, "chat-ask"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_answer_that_was_only_files_is_kept_for_the_line_too_and_restore_puts_the_file_on_the_field(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-lost-files-alone");
    let only = file_of(&dir, "shot.png", 4);
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.ask_attach(std::slice::from_ref(&only), cx))).unwrap();
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-ask-lost"), "a file is an answer too: {:?}", names_with(&boxes, "chat-ask"));
        click_on(window, cx, "chat-ask-lost-restore");
        assert_eq!(view.read(cx).attached(), [only.to_string_lossy().into_owned()], "the file is on the field");
        assert_eq!(view.read(cx).draft(cx), "", "no words were written, and none are put in the field");
    })
    .unwrap();
}

#[gpui_kit::test]
fn dismiss_lets_the_files_go_with_the_words(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-lost-files-dismissed");
    let only = file_of(&dir, "shot.png", 4);
    let (_guard, handle, terminal, view) = asked(cx, question(true, true, None));
    type_into_card(cx, handle, &view, "never mind");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.ask_attach(std::slice::from_ref(&only), cx))).unwrap();
    goes_away(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        click_on(window, cx, "chat-ask-lost-dismiss");
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-ask-lost"), "{:?}", names_with(&boxes, "chat-ask"));
        assert!(view.read(cx).attached().is_empty(), "the files are let go with the line");
        assert_eq!(view.read(cx).draft(cx), "");
    })
    .unwrap();
}
