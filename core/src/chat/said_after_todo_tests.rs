//! The words that come after a call that updates the to-do list. The call has no row (`ChatLog::hushes`), so it is where the message before it ended: what the agent says next is a message of
//! its own, and the pieces of that message go on in its row. A first piece that the agent marked as new left the mark of the call unspent, and the piece after it, which goes on from the first,
//! was taken for the beginning of another message: one answer was two rows, the first of them a word long (Hermes Agent 1.0.0, `captures/hermes-1.0.0-plan.jsonl`).

use super::*;
use crate::testkit::small::{log_of as told, user};

fn said(text: &str, fresh: bool) -> Event {
    Event::Said { text: text.into(), fresh }
}

fn todos_begin(id: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: "Update todos".into(), kind: "other".into(), parent: None, agent: None, args: None }
}

/// A call that updates the to-do list, from its beginning to its end.
fn todos(id: &str) -> [Event; 2] {
    [todos_begin(id), Event::ToolEnded { id: id.into(), title: "Update todos".into(), ok: true, details: Vec::new(), stopped: false }]
}

fn messages(log: &ChatLog) -> Vec<&str> {
    log.items.iter().filter_map(|item| if let Item::Said(text) = item { Some(text.as_str()) } else { None }).collect()
}

#[test]
fn a_message_that_begins_marked_as_new_after_a_todo_call_is_one_row_whatever_its_pieces() {
    let mut events = vec![user("plan it"), said("Planning.", true)];
    events.extend(todos("t1"));
    events.extend([said("Done", true), said(".", false), said(" All set.", false)]);
    assert_eq!(messages(&told(events)), ["Planning.", "Done. All set."]);
}

#[test]
fn words_that_name_no_message_are_parted_from_what_came_before_the_call_and_go_on_in_their_own_row() {
    let mut events = vec![user("plan it"), said("Before.", false)];
    events.extend(todos("t1"));
    events.extend([said("After", false), said(" it.", false)]);
    assert_eq!(messages(&told(events)), ["Before.", "After it."]);
}

#[test]
fn each_call_parts_the_words_after_it_once_and_the_same_call_told_again_in_the_middle_of_words_parts_nothing() {
    let mut events = vec![user("plan it"), said("One.", true)];
    events.extend(todos("t1"));
    events.extend([said("Two", true), said(" and more.", false)]);
    // Told again, a call is no new place: its first telling was where the message before it ended.
    events.push(todos_begin("t1"));
    events.push(said(" Still two.", false));
    events.extend(todos("t2"));
    events.push(said("Three.", true));
    assert_eq!(messages(&told(events)), ["One.", "Two and more. Still two.", "Three."]);
}

#[test]
fn a_message_in_pieces_with_no_todo_call_before_it_is_one_row_and_a_new_message_is_another() {
    let events = vec![user("say it"), said("Part", true), said(" one.", false), said("Next.", true)];
    assert_eq!(messages(&told(events)), ["Part one.", "Next."]);
}
