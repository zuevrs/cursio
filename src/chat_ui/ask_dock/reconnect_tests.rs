use super::*;

#[test]
fn reconnect_repeats_a_draft_once_and_stale_clicks_cannot_consume_the_next() {
    let save = |old, id, words: &str| Lost::keep(old, (id, 0, 7), words.into(), vec!["note.md".into()], 4);
    let first = save(None, 11, "first");
    let stale = first.revision.clone();
    let repeated = save(Some(first), 11, "first");
    assert!(!repeated.owns(&stale));
    let second = save(Some(repeated), 12, "second");
    let press = second.revision.clone();
    let retry = second.advance(vec!["note.md".into()]).unwrap();
    assert!(!retry.owns(&press));
    assert!(retry.words.is_empty());
    assert_eq!(retry.files, ["note.md"]);
    let earlier = retry.advance(Vec::new()).unwrap();
    assert_eq!(earlier.words, "first");
    assert_eq!(earlier.files, ["note.md"]);
    assert!(earlier.advance(Vec::new()).is_none());
}

#[test]
fn a_new_message_retires_earlier_answers_even_before_the_strip_is_drawn() {
    let first = Lost::keep(None, (1, 0, 4), "before".into(), vec![], 3);
    let next = Lost::keep(Some(first), (1, 0, 5), "after".into(), vec![], 4);
    assert!(next.advance(Vec::new()).is_none());
}

#[test]
fn only_the_current_question_can_confirm_a_pending_answer() {
    let mut ask = Ask {
        id: 8, what: AskKind::Question, title: "Which file?".into(), offers: vec![], details: vec![],
        shape: chat::Shape::default(), answer: Some(chat::Answer { label: Some("main.rs".into()), ok: true }),
    };
    let place = place_of(&ask);
    let mut history = vec![Item::Ask(Box::new(ask.clone()))];
    assert!(answer_for(&history, place).unwrap().ok);
    ask.title = "Which folder?".into();
    history.push(Item::Ask(Box::new(ask.clone())));
    assert!(answer_for(&history, place).is_none());
    ask.title = "Which file?".into();
    ask.answer = None;
    history.push(Item::Ask(Box::new(ask)));
    assert!(answer_for(&history, place).is_none());
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn late_confirmation_retires_the_recovery_action_without_sending_again(cx: &mut gpui_kit::TestAppContext) {
    use crate::chat::Event;
    use crate::chat_ui::window_tests::{chat_window, forget_told, said_so};
    let question = || Event::Ask {
        id: 8, what: AskKind::Question, title: "Which file?".into(), offers: vec![], details: vec![],
        shape: chat::Shape { free: Some("File".into()), ..chat::Shape::default() },
    };
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![question()]);
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        view.update(cx, |view, cx| {
            view.ask_sync(window, cx);
            view.ask.field.update(cx, |field, cx| field.type_text("main.rs", window, cx));
            view.ask_act(Act::Send, window, cx);
            assert!(view.ask.draft.sent);
        });
        let sent = said_so().len();
        assert!(sent > 0);
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset], cx));
        view.update(cx, |view, cx| view.ask_sync_with(false, window, cx));
        let stale = view.read(cx).ask.lost.clone().unwrap();
        terminal.update(cx, |terminal, cx| terminal.hears(&[
            question(), Event::Answered { id: 8, label: Some("main.rs".into()), ok: true }
        ], cx));
        view.update(cx, |view, cx| {
            view.lost_hand_over(stale, window, cx);
            assert!(view.lost_strip(false, cx).is_none());
            assert!(view.draft(cx).is_empty());
        });
        assert_eq!(said_so().len(), sent);
    }).unwrap();
}
