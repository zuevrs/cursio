//! Which item is the answer that is being said (`ChatLog::writing_item`), as data with no window. What the Thread mends and paces of an answer that is being written (the marks that are not
//! yet a block, the table that has nothing under it, the fade of the words) it does for this item and for no other, so that the item must be the answer also while the person has written
//! the next message and it waits behind it: the Thread had taken the last item for the end and, with a message there, drew the answer as a finished one (the second scene of
//! `no_flash_scenes` shows what that cost: a table written under the pointer of a message that waits was drawn row by row with its three items going up and down under it).

use crate::chat::{ChatLog, Event, Item};

fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn message(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

fn said(text: &str, fresh: bool) -> Event {
    Event::Said { text: text.into(), fresh }
}

#[test]
fn no_answer_is_being_said_before_a_turn_is_at_work_or_where_the_last_thing_is_not_words() {
    let log = told(vec![message("read the rows", false)]);
    assert_eq!(log.writing_item(), None, "a message and no turn at work");
    let log = told(vec![message("read the rows", false), Event::Started]);
    assert_eq!(log.writing_item(), None, "a turn at work that has said nothing yet: the last item is the message");
    let log = told(vec![Event::Started, said("I will read them", true)]);
    assert_eq!(log.writing_item(), Some(0), "words, with a turn at work");
    let log = told(vec![said("I will read them", true)]);
    assert_eq!(log.writing_item(), None, "words that no turn is saying are an answer that is said (a Thread told again from its file)");
}

#[test]
fn the_answer_is_the_last_item_that_does_not_wait_and_a_message_that_waits_is_not_its_end() {
    let mut log = told(vec![message("read the rows", false), Event::Started, said("I will read them", true)]);
    let answer = log.items.len() - 1;
    assert!(matches!(log.items[answer], Item::Said(_)));
    assert_eq!(log.writing_item(), Some(answer), "the words, as they come");
    log.apply(message("and then the list", true));
    log.apply(message("and the fold", true));
    assert_eq!(log.items.len(), answer + 3, "two messages wait at the end");
    assert!(matches!(log.items.last(), Some(Item::User { queued: true, .. })), "the last item is a message that waits: {:?}", log.items);
    assert_eq!(log.writing_item(), Some(answer), "the answer is still the one being said, with the two behind it");
    log.apply(said(" and the rows", false));
    assert_eq!(log.writing_item(), Some(answer), "and the words that come go on into it, before what waits");
}
