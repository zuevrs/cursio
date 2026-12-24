//! What the rows say of their agent's sign-in (`sign_in_signs.rs`), and that a Thread that went to its file keeps the answer and is not read back for it. Logic only: no real agent.

use super::filed_rows::{MIN_ROWS, SIGN_IN};
use super::{sign_in_signs, AskKind, ChatLog, Event, Item, Rows, Shape};

fn card(id: u64) -> Event {
    Event::Ask {
        id,
        what: AskKind::Question,
        title: "Gemini CLI is not signed in".into(),
        details: Vec::new(),
        offers: vec!["Log in with Google".into()],
        shape: Shape { sign_in: true, ..Shape::default() },
    }
}

/// Words that begin a message. Two messages one after the other say different words: the same words told again as new, with no row between, are one message told twice and make one row.
fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn of(events: Vec<Event>) -> (usize, bool) {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    sign_in_signs::of_rows(&log.items)
}

#[test]
fn the_rows_say_how_much_the_agent_did_and_whether_the_card_is_the_newest_sign() {
    assert_eq!(of(Vec::new()), (0, false), "nothing in it");
    assert_eq!(of(vec![card(1)]), (0, true), "the card is up");
    assert_eq!(of(vec![card(1), Event::Answered { id: 1, label: Some("Log in with Google".into()), ok: true }]), (0, true), "a way was chosen on it: still the newest sign");
    assert_eq!(of(vec![card(1), said("Hello")]), (1, false), "the agent spoke after the card");
    assert_eq!(of(vec![said("Hello"), card(2)]), (1, true), "it spoke, and then asked again");
    assert_eq!(of(vec![said("Hello"), card(2), said("Here again"), said("And once more")]), (3, false), "and spoke again, in two messages");
}

#[test]
fn a_question_in_reply_to_a_message_can_be_the_first_thing_the_agent_says_after_sign_in() {
    let message = |queued| Event::User { text: "Hello".into(), queued, files: Vec::new() };
    let question = |shape| Event::Ask {
        id: 2,
        what: AskKind::Question,
        title: "What shall I work on?".into(),
        details: Vec::new(),
        offers: vec!["Review".into()],
        shape,
    };
    let page = Shape { paged: true, ..Shape::default() };
    assert_eq!(of(vec![message(false), card(1), question(page.clone())]), (0, true));
    assert_eq!(of(vec![card(1), message(true), question(page.clone())]), (0, true));
    for shape in [Shape::default(), Shape { secret: true, ..page.clone() }, Shape { later: true, ..page.clone() }] {
        assert_eq!(of(vec![card(1), message(false), question(shape)]), (0, true));
    }
    for shape in [page, Shape { kept: true, ..Shape::default() }] {
        assert_eq!(of(vec![card(1), message(false), question(shape.clone())]), (1, false));
        assert_eq!(of(vec![card(1), message(false), question(shape), card(3)]), (1, true));
    }
}

#[test]
fn a_thread_that_went_to_its_file_keeps_what_its_rows_said_of_the_sign_in_and_is_read_again_where_the_rows_change() {
    let mut rows = Rows::new((0..MIN_ROWS).map(|at| Item::Said(format!("Answer {at}\n"))).collect());
    let mut log = ChatLog::default();
    log.apply(card(1));
    rows.extend(log.items.iter().cloned());
    assert!(rows.look_asking(true, true, |held| {
        assert!(!held.is_filed(), "asked while the rows are still in memory");
        held.memo(SIGN_IN, sign_in_signs::of_rows);
    }));
    assert!(rows.is_filed());
    assert_eq!(rows.memo(SIGN_IN, |_| -> (usize, bool) { panic!("read back for what was asked before the filing") }), (MIN_ROWS, true));
    assert!(rows.is_filed(), "nothing was read back");
    // The agent speaks: the rows change, and the next answer is of the rows as they are.
    rows.push(Item::Said("Back again".into()));
    assert_eq!(rows.memo(SIGN_IN, sign_in_signs::of_rows), (MIN_ROWS + 1, false));
}
