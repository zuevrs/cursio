//! A message that an agent tells a second time, word for word, as a message of its own. Codex's `/review` and `/review-branch` carry their finding twice: the engine got two
//! `said` events with the same whole text, the first not marked as new and the second marked as new, and the Thread drew the review in two messages one under the other
//! (a real run of the typed lines of Codex's screen). Words that equal the message just above them, with nothing between the two, are that message told again.

use super::*;
use crate::testkit::small::{log_of as told, user};

fn said(text: &str, fresh: bool) -> Event {
    Event::Said { text: text.into(), fresh }
}

fn ran(id: &str, title: &str) -> [Event; 2] {
    [
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false },
    ]
}

fn messages(log: &ChatLog) -> Vec<&str> {
    log.items.iter().filter_map(|item| if let Item::Said(text) = item { Some(text.as_str()) } else { None }).collect()
}

const FINDING: &str = "[P1] Restore addition in add\n\nThe branch changes `a + b` to `a - b`, so every sum is wrong.";

#[test]
fn the_finding_of_a_review_that_is_told_again_as_a_new_message_is_read_once() {
    let mut events = vec![user("/review-branch main")];
    events.extend(ran("c1", "git diff main...work"));
    events.extend([said(FINDING, false), said(FINDING, true)]);
    let log = told(events);
    assert_eq!(messages(&log), [FINDING]);
    // What comes of the turn after it is a new message, and the words that ended the first are not touched.
    let mut log = log;
    log.apply(said("Anything else?", true));
    assert_eq!(messages(&log), [FINDING, "Anything else?"]);
}

#[test]
fn words_that_are_not_the_same_or_have_a_row_between_them_stay_two_messages() {
    // Not the same words: a second message that only begins like the first is a message of its own.
    let log = told(vec![user("go"), said(FINDING, false), said("[P1] Restore addition in add", true)]);
    assert_eq!(messages(&log), [FINDING, "[P1] Restore addition in add"]);
    // The same words with a call between them were said twice: they were two messages that the agent made.
    let mut events = vec![user("go"), said("Checking.", false)];
    events.extend(ran("c1", "ls"));
    events.push(said("Checking.", true));
    assert_eq!(messages(&told(events)), ["Checking.", "Checking."]);
    // The same words after a message of the person are an answer again.
    let log = told(vec![user("say ok"), said("ok", false), user("say ok"), said("ok", true)]);
    assert_eq!(messages(&log), ["ok", "ok"]);
}

#[test]
fn what_streams_in_pieces_is_still_one_message_and_a_blank_one_is_never_taken_for_a_repeat() {
    let log = told(vec![user("go"), said("Part one, ", false), said("part two.", false)]);
    assert_eq!(messages(&log), ["Part one, part two."]);
    // Two blank messages are not the same message told again: nothing is drawn for either, and the rule leaves them to the rows that already treat them.
    let log = told(vec![user("go"), said(" ", false), said(" ", true)]);
    assert_eq!(messages(&log).len(), 2);
}
