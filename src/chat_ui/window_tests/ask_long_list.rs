//! A card that asks with a list as long as a message can make it is drawn in the time of a frame: it holds the first `MOST_ROWS` of the offers, the last
//! row it holds answers with the offer it stands for, and the Thread does not wait on rows that nobody sees (`ask_card::long_lists_tests` pins the
//! card's spec; this is the window that draws it).

use super::*;
use crate::chat_ui::ask_card::{Act, MOST_ROWS};
use crate::testkit::mutate::within;

fn asked_with(offers: usize, what: AskKind, shape: chat::Shape) -> Vec<Event> {
    vec![
        Event::User { text: "choose".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Ask { id: 21, what, title: "Which one?".into(), details: vec![], offers: (0..offers).map(|at| format!("Choice {at}")).collect(), shape },
    ]
}

#[gpui_kit::test]
fn a_question_of_a_hundred_thousand_choices_is_drawn_in_the_time_of_a_frame_and_its_last_row_answers_with_its_own_offer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, asked_with(100_000, AskKind::Question, chat::Shape::default()));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        forget_told();
        let boxes = within("a frame of a card of a hundred thousand choices", 1, || drawn_at(window, cx, 900.0));
        assert!(boxes.contains_key("chat-ask-21"), "the card is drawn: {:?}", names_with(&boxes, "chat-"));
        let last = MOST_ROWS - 1;
        view.update(cx, |view, cx| view.ask_act(Act::Row(last), window, cx));
        assert_eq!(said_so(), [chat::Input::Answer { ask: 21, choice: Some(last) }], "the last row that is held answers with its own offer");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_permission_of_a_hundred_thousand_offers_that_is_a_list_is_drawn_in_the_time_of_a_frame(cx: &mut TestAppContext) {
    let shape = chat::Shape { ways: vec!["other".to_string(); 100_000], ..chat::Shape::default() };
    let (_guard, handle, _terminal, view) = chat_window(cx, true, asked_with(100_000, AskKind::Permission, shape));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        let boxes = within("a frame of a permission card of a hundred thousand offers", 1, || drawn_at(window, cx, 900.0));
        assert!(boxes.contains_key("chat-ask-21"), "the card is drawn: {:?}", names_with(&boxes, "chat-"));
    })
    .unwrap();
}
