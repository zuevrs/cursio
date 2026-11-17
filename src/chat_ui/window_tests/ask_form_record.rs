//! The record that an answered FORM leaves in the Thread (his A948f with b2063): the fields of a form that the window pages through are ONE ask, and what it was
//! answered with is ONE label, the answers of the fields joined as a set's are, so the record is the card of a set, `2 questions` with a row for each field in
//! order. It was one row that was named for the last field alone and said the answers of both fields as that field's answer. What the rows say in words is
//! `ask_card::record`'s own tests; these look at the boxes, and at the names that the window keeps of the fields as the card stands at each of them, which is
//! where the rows get theirs.

use super::ask_attach::asked;
use super::permit_card::inside;
use super::*;
use crate::chat_ui::ask_card::record::note_name;

/// Field `at` of a form of two that the program pages through, as it tells it. One id stands for the whole form.
fn field(at: usize) -> Event {
    Event::Ask {
        id: 52,
        what: AskKind::Question,
        title: if at == 0 { "Which change?" } else { "Which parts?" }.into(),
        details: vec![],
        offers: vec!["Ship it".into(), "Docs".into(), "Tests".into()],
        shape: chat::Shape { step: Some((at, 2)), paged: true, ..chat::Shape::default() },
    }
}

/// The question as the conversation holds it, for the names that the window keeps of the fields it saw asked.
fn ask_of(event: Event) -> chat::Ask {
    let Event::Ask { id, what, title, details, offers, shape } = event else { panic!("an ask") };
    chat::Ask { id, what, title, details, offers, shape, answer: None }
}

/// What the Thread draws at 900 points, after the frames that a list takes to know its rows.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        drawn_again(window, cx)
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_window_remembers_each_field_of_a_form_as_the_card_stands_at_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, field(0));
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[field(1)], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
    let names = cx.update(|cx| view.read(cx).ask.names.get(&52).cloned());
    assert_eq!(names, Some(vec!["Which change?".to_string(), "Which parts?".to_string()]), "the names of the two fields, in the order they were asked");
}

#[gpui_kit::test]
fn an_answered_form_is_one_card_with_a_row_for_each_field_in_order(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "ship it".into(), queued: false, files: Vec::new() },
        field(1),
        Event::Answered { id: 52, label: Some("Ship it \u{b7} Docs, Tests".into()), ok: true },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    // The window saw both fields asked, as the test above shows, and the rows of the answer are named from what it kept.
    cx.update(|cx| {
        view.update(cx, |view, _| {
            for at in 0..2 {
                note_name(&mut view.ask.names, &ask_of(field(at)));
            }
        })
    });
    let boxes = drawn(cx, handle);
    let card = *boxes.get("chat-answered-52").unwrap_or_else(|| panic!("one card for the form: {:?}", names_with(&boxes, "chat-")));
    let rows: Vec<_> = (0..2)
        .map(|at| *boxes.get(format!("chat-answered-52-row-{at}").as_str()).unwrap_or_else(|| panic!("row {at}: {:?}", names_with(&boxes, "chat-answered"))))
        .collect();
    assert!(!boxes.contains_key("chat-answered-52-row-2"), "two fields, two rows: {:?}", names_with(&boxes, "chat-answered"));
    assert_eq!(names_with(&boxes, "chat-answered").len(), 3, "the card and its two rows, and no card for the second field: {:?}", names_with(&boxes, "chat-answered"));
    assert!(rows[0].1 + rows[0].3 <= rows[1].1 + 0.5, "the rows are in the order of the fields and do not overlap: {:?} then {:?}", rows[0], rows[1]);
    for row in &rows {
        assert!(inside(*row, card), "{row:?} is inside the card {card:?}");
        assert!(row.3 >= 26.0 - 0.5, "a row is as tall as the rows of the other cards: {row:?}");
    }
    assert!(card.1 + 26.0 - 0.5 <= rows[0].1, "the head `2 questions` stands over the first row: card {card:?}, first row {:?}", rows[0]);
}

#[gpui_kit::test]
fn a_form_that_was_never_seen_asked_is_a_row_for_each_answer_all_the_same(cx: &mut TestAppContext) {
    // The window opened on a Thread that was kept: the form was answered before this window saw one of its fields, so there are no names to give the rows.
    let said = vec![
        Event::User { text: "ship it".into(), queued: false, files: Vec::new() },
        field(1),
        Event::Answered { id: 52, label: Some("a \u{b7} b".into()), ok: true },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    let boxes = drawn(cx, handle);
    for at in 0..2 {
        assert!(boxes.contains_key(format!("chat-answered-52-row-{at}").as_str()), "row {at}: {:?}", names_with(&boxes, "chat-answered"));
    }
}
