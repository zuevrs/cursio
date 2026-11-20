//! The card of a choice of many that omp 19.0.0 asks as a list of ticks (a `select` that omp asks again after every pick; `acp::omp_rpc`, `Ticks`). The Thread has ONE card of it
//! and never sees the list come back: the offers are the rows that can be ticked, the one that omp's list had ticked opens ticked, the row for words is the card's own, and one
//! button sends every tick and the words as one answer, which the bridge then plays to omp pick by pick (its own tests, `acp/tests/omp_multi_select_tests.rs`).

use super::ask_attach::asked;
use super::*;
use crate::chat_ui::ask_card::Act;

/// What the bridge puts to the window for the list of the recording: three offers to tick, a row for words, and the third offer ticked as omp's list had it.
fn omp_ticks() -> Event {
    Event::Ask {
        id: 51,
        what: AskKind::Question,
        title: "Which of these do you want? (Tick two, or add your own.)".into(),
        details: vec![],
        offers: vec!["ALPHA".into(), "BRAVO".into(), "CHARLIE".into()],
        shape: chat::Shape { multi: true, free: Some("Other (type your own)".into()), picked: vec![2], ..chat::Shape::default() },
    }
}

#[gpui_kit::test]
fn the_list_of_ticks_of_omp_is_one_card_that_sends_every_tick_and_the_words_as_one_answer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, omp_ticks());
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        for name in ["chat-ask-51-0", "chat-ask-51-1", "chat-ask-51-2", "chat-ask-51-other", "chat-ask-51-send"] {
            assert!(boxes.contains_key(name), "{name}: {:?}", names_with(&boxes, "chat-ask-51"));
        }
        assert!(!boxes.contains_key("chat-ask-51-3"), "three offers and the row for words, and no fourth row: {:?}", names_with(&boxes, "chat-ask-51"));
        assert_eq!(view.read(cx).ask.draft.picks, [2], "the offer that omp's list had ticked opens ticked");
        // A press on a row ticks it or takes its tick off, and sends nothing.
        view.update(cx, |view, cx| {
            view.ask_act(Act::Row(0), window, cx);
            view.ask_act(Act::Row(1), window, cx);
            view.ask_act(Act::Row(2), window, cx);
        });
        assert!(said_so().is_empty(), "ticks are no answer: {:?}", said_so());
        let mut ticked = view.read(cx).ask.draft.picks.clone();
        ticked.sort_unstable();
        assert_eq!(ticked, [0, 1], "the first two are ticked and the third was taken off");
        // The row for words opens its field, and the words are written in it.
        view.update(cx, |view, cx| view.ask_act(Act::Row(3), window, cx));
        let _open = drawn_again(window, cx);
        window.input("my own line", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        assert!(
            matches!(said_so().as_slice(), [chat::Input::Pick { ask: 51, chosen, text }] if chosen == &[0, 1] && text.as_deref() == Some("my own line")),
            "every tick and the words, in one answer: {:?}",
            said_so()
        );
    })
    .unwrap();
}
