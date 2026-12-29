//! The question that waits and the counts of the messages of the person (`Rows::asked`, `queued_users`, `sent_users`) are told from one walk over the rows that is kept for as long as
//! nothing changes them. These tests change the rows in every way the window does and ask again: an answer that was kept must never outlive the rows it was found in.

use super::{Answer, Ask, AskKind, Item, Rows};

fn ask(id: u64, answered: bool) -> Item {
    Item::Ask(Box::new(Ask {
        id,
        what: AskKind::Question,
        title: format!("Which {id}?"),
        details: Vec::new(),
        offers: Vec::new(),
        shape: Default::default(),
        answer: answered.then_some(Answer { label: None, ok: true }),
    }))
}

fn user(text: &str, queued: bool) -> Item {
    Item::User { text: text.into(), queued, files: Vec::new() }
}

/// A long Thread of messages, with nothing that waits.
fn long() -> Vec<Item> {
    (0..2_000).map(|at| if at % 2 == 0 { user("Question", false) } else { Item::Said(format!("Answer {at}")) }).collect()
}

#[test]
fn the_question_that_waits_is_the_last_one_with_no_answer_and_is_found_again_after_each_change() {
    let mut rows = Rows::new(long());
    assert!(rows.asked().is_none(), "none waits");
    assert!(rows.asked().is_none(), "asked again, the same");
    rows.push(ask(1, false));
    assert_eq!(rows.asked().map(|ask| ask.id), Some(1), "a question that came is seen at once");
    rows.push(ask(2, false));
    assert_eq!(rows.asked().map(|ask| ask.id), Some(2), "the last one that has no answer");
    let last = rows.len() - 1;
    rows[last] = ask(2, true);
    assert_eq!(rows.asked().map(|ask| ask.id), Some(1), "an answer that was given takes it away and the earlier one that has none is the one");
    let first = rows.len() - 2;
    rows[first] = ask(1, true);
    assert!(rows.asked().is_none(), "all answered");
    rows.pop();
    rows.pop();
    assert!(rows.asked().is_none(), "the rows that held them are gone");
}

#[test]
fn a_question_that_stands_at_the_front_is_found_and_the_places_move_with_the_rows() {
    let mut rows = Rows::new(long());
    rows.insert(0, ask(5, false));
    assert_eq!(rows.asked().map(|ask| ask.id), Some(5));
    rows.insert(0, user("Before it", false));
    assert_eq!(rows.asked().map(|ask| ask.id), Some(5), "its place moved by one and it is still the one");
    rows.remove(1);
    assert!(rows.asked().is_none(), "the question was taken out");
}

#[test]
fn the_messages_that_went_and_the_messages_that_wait_are_counted_again_after_each_change() {
    let mut rows = Rows::new(long());
    assert_eq!((rows.sent_users(), rows.queued_users()), (1_000, 0));
    rows.push(user("Waits", true));
    assert_eq!((rows.sent_users(), rows.queued_users()), (1_000, 1), "a message that waits is no message that went");
    rows.push(user("Waits too", true));
    assert_eq!((rows.sent_users(), rows.queued_users()), (1_000, 2));
    let first_queued = rows.len() - 2;
    if let Item::User { queued, .. } = &mut rows[first_queued] {
        *queued = false;
    }
    assert_eq!((rows.sent_users(), rows.queued_users()), (1_001, 1), "the one that was taken into the turn went");
    rows.retain(|item| !matches!(item, Item::User { queued: true, .. }));
    assert_eq!((rows.sent_users(), rows.queued_users()), (1_001, 0));
}

#[test]
fn a_thread_that_lies_in_its_file_still_tells_the_question_that_waits_and_is_not_read_back_for_it() {
    let scratch = crate::testkit::scratch::Scratch::new("filed-rows-scan");
    let mut items = (0..super::filed_rows::MIN_ROWS).map(|at| Item::Said(format!("Answer {at}"))).collect::<Vec<_>>();
    items.push(ask(7, false));
    let mut rows = Rows::new(items);
    assert_eq!(rows.asked().map(|ask| ask.id), Some(7), "from the rows in memory");
    rows.file_away(scratch.path()).unwrap();
    assert!(rows.is_filed());
    assert_eq!(rows.asked().map(|ask| ask.id), Some(7), "from the cards that stayed in memory");
    assert!(rows.is_filed(), "no read of the rows");
    rows.push(ask(8, false));
    assert_eq!(rows.asked().map(|ask| ask.id), Some(8), "a change brings the rows back and the question is the new one");
}
