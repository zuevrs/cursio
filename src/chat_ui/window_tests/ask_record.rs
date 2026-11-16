//! The record that an answered question leaves in the Thread (b2063, N07): ONE card of the Thread's own style where there was a bare line. A set of questions
//! that the program keeps is one card, `3 questions`, with a row for each (`Scope -> Desktop, iOS`), a question that was asked alone is a card of one row, and a
//! question that was closed with no answer says `Not answered`. What the card says in words is `ask_card::record`'s own tests; these look at the boxes: one
//! card, a row for each question, the rows in order and inside it, and no second card for the rest of a set; and that the window remembers each question of a set as
//! the card stands at it, which is where the rows get their names.

use super::ask_attach::{asked, question};
use super::permit_card::inside;
use super::*;
use crate::chat_ui::ask_card::record::note_name;

/// One of three questions that the program keeps as a set (one number for all of them), the question number `at` of them.
fn set_at(at: usize, title: &str) -> Event {
    Event::Ask {
        id: 41,
        what: AskKind::Question,
        title: title.into(),
        details: vec![],
        offers: vec!["Desktop".into(), "iOS".into()],
        shape: chat::Shape { kept: true, step: Some((at, 3)), multi: true, free: Some("Other".into()), ..chat::Shape::default() },
    }
}

/// The agent asks the next question of the set, and the window is told.
fn next_question(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, ask: Event) {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[ask], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
}

/// The question as the conversation holds it, for the names that the window keeps of the questions it saw asked.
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
fn the_window_remembers_each_question_of_a_set_as_the_card_stands_at_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, set_at(0, "Scope?"));
    next_question(cx, handle, &terminal, &view, set_at(1, "Format?"));
    next_question(cx, handle, &terminal, &view, set_at(2, "Deadline?"));
    let names = cx.update(|cx| view.read(cx).ask.names.get(&41).cloned());
    assert_eq!(names, Some(vec!["Scope?".to_string(), "Format?".to_string(), "Deadline?".to_string()]), "the names of the three, in the order they were asked");
}

#[gpui_kit::test]
fn a_set_that_was_answered_is_one_card_with_a_row_for_each_question_in_order(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "plan it".into(), queued: false, files: Vec::new() },
        set_at(2, "Deadline?"),
        Event::Answered { id: 41, label: Some("Desktop, iOS \u{b7} A short table \u{b7} Skipped".into()), ok: true },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    // The window saw the three asked, as the test above shows, and the row of the answer is made from what it kept.
    cx.update(|cx| {
        view.update(cx, |view, _| {
            for (at, title) in ["Scope?", "Format?", "Deadline?"].into_iter().enumerate() {
                note_name(&mut view.ask.names, &ask_of(set_at(at, title)));
            }
        })
    });
    let boxes = drawn(cx, handle);
    let card = *boxes.get("chat-answered-41").unwrap_or_else(|| panic!("one card for the set: {:?}", names_with(&boxes, "chat-")));
    let rows: Vec<_> = (0..3)
        .map(|at| *boxes.get(format!("chat-answered-41-row-{at}").as_str()).unwrap_or_else(|| panic!("row {at}: {:?}", names_with(&boxes, "chat-answered"))))
        .collect();
    assert!(!boxes.contains_key("chat-answered-41-row-3"), "three questions, three rows: {:?}", names_with(&boxes, "chat-answered"));
    for pair in rows.windows(2) {
        assert!(pair[0].1 + pair[0].3 <= pair[1].1 + 0.5, "the rows are in the order of the questions and do not overlap: {:?} then {:?}", pair[0], pair[1]);
    }
    for row in &rows {
        assert!(inside(*row, card), "{row:?} is inside the card {card:?}");
        assert!(row.3 >= 26.0 - 0.5, "a row is as tall as the rows of the other cards: {row:?}");
    }
    assert!(card.1 + 26.0 - 0.5 <= rows[0].1, "the head `3 questions` stands over the first row: card {card:?}, first row {:?}", rows[0]);
}

#[gpui_kit::test]
fn a_question_that_was_asked_alone_is_a_card_of_one_row_and_one_that_was_closed_is_one_too(cx: &mut TestAppContext) {
    for label in [Some("Left"), None] {
        let said = vec![
            Event::User { text: "choose".into(), queued: false, files: Vec::new() },
            question(false, false, None),
            Event::Answered { id: 31, label: label.map(str::to_string), ok: label.is_some() },
        ];
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
        let boxes = drawn(cx, handle);
        let card = *boxes.get("chat-answered-31").unwrap_or_else(|| panic!("{label:?}: the card: {:?}", names_with(&boxes, "chat-")));
        let row = *boxes.get("chat-answered-31-row-0").unwrap_or_else(|| panic!("{label:?}: its one row: {:?}", names_with(&boxes, "chat-answered")));
        assert!(!boxes.contains_key("chat-answered-31-row-1"), "{label:?}: one question, one row");
        assert!(inside(row, card), "{label:?}: {row:?} is inside {card:?}");
        assert!(card.3 < 2.0 * 26.0 + 8.0, "{label:?}: a card of one row and no head: {card:?}");
    }
}

#[gpui_kit::test]
fn a_set_that_was_never_seen_asked_is_a_row_for_each_answer_all_the_same(cx: &mut TestAppContext) {
    // The window opened on a Thread that was kept: the set was answered before this window saw one of its questions, so there are no names to give the rows.
    let said = vec![
        Event::User { text: "plan it".into(), queued: false, files: Vec::new() },
        set_at(2, "Deadline?"),
        Event::Answered { id: 41, label: Some("a \u{b7} b \u{b7} c".into()), ok: true },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        for at in 0..3 {
            assert!(boxes.contains_key(format!("chat-answered-41-row-{at}").as_str()), "row {at}: {:?}", names_with(&boxes, "chat-answered"));
        }
    })
    .unwrap();
}
