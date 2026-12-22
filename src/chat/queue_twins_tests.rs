//! A message that waits is told in the same words whether it is new or came back (a steer that the agent did not take: `Engine::give_back_steer`), and the program names neither, so the window
//! has the words and the files of the rows alone to tell what a message is. What is kept here is that a message is one row and never two where the order of what is told says so (the row that stood
//! for a first message before the agent was up, a turn that began with no message of the person's), and that a message is not taken for another where the words cannot say that it is (the
//! message that began the turn, one of an earlier turn, other files, two that wait). Two messages of one turn in the same words and files cannot be told apart by this: the program would have to say
//! which of the two it tells.

use super::*;
use crate::testkit::small::{log_of, said_event, user};

fn on_its_way() -> ChatLog {
    log_of(vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None }])
}

fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

fn working() -> Event {
    Event::Working { doing: Some("reading".into()), secs: 1 }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

fn queued(text: &str) -> Event {
    queued_with(text, &[])
}

fn queued_with(text: &str, files: &[&str]) -> Event {
    Event::User { text: text.into(), queued: true, files: files.iter().map(|file| file.to_string()).collect() }
}

/// The rows that say a message of the person's, in their order, each with whether it waits.
fn messages(log: &ChatLog) -> Vec<(&str, bool)> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::User { text, queued, .. } => Some((text.as_str(), *queued)),
            _ => None,
        })
        .collect()
}

/// The files of the row `at`.
fn files_of(log: &ChatLog, at: usize) -> Vec<String> {
    match &log.items[at] {
        Item::User { files, .. } => files.clone(),
        other => panic!("no message at {at}: {other:?}"),
    }
}

// ---- the first message, held back -------------------------------------------------------------------------------------------------------

#[test]
fn a_first_message_that_the_program_holds_back_is_the_row_that_stood_for_it_and_makes_no_second() {
    let mut log = on_its_way();
    log.apply(Event::Early { text: "Fix the build".into() });
    assert_eq!(log.early_mark(0), Some(Early::Waits), "the words stand as a row before the agent is up");
    // No room under the limit (or the access waits for the person, or the account moved): the program tells the message as one that waits.
    log.apply(queued("Fix the build"));
    assert_eq!(messages(&log), [("Fix the build", true)], "one row, and it waits: {:?}", log.items);
    assert_eq!(log.early_row(), None, "the message is told, so the wait for the agent is over");
    assert!(log.early_words.is_none());
    // Room is found and the turn begins: the row that waited is the message that began it.
    log.apply(Event::Started);
    assert_eq!(messages(&log), [("Fix the build", false)], "{:?}", log.items);
}

#[test]
fn the_words_of_a_message_that_the_person_said_before_the_agent_was_up_are_taken_the_same_way() {
    let mut log = on_its_way();
    log.put_early("hello".into(), Vec::new());
    log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
    log.apply(queued("hello"));
    assert_eq!(messages(&log), [("hello", true)], "{:?}", log.items);
}

#[test]
fn another_message_that_waits_leaves_the_row_of_the_first_words_alone() {
    let mut log = on_its_way();
    log.apply(Event::Early { text: "first".into() });
    log.apply(queued("second"));
    assert_eq!(messages(&log), [("first", false), ("second", true)], "{:?}", log.items);
    assert_eq!(log.early_mark(0), Some(Early::Waits), "the first words still wait for the agent");
}

#[test]
fn the_files_that_the_program_took_are_the_files_of_the_row_that_waits() {
    let mut log = on_its_way();
    log.put_early("look".into(), vec!["/a.png".into(), "/b.png".into()]);
    log.apply(queued_with("look", &["/a.png"]));
    assert_eq!(messages(&log), [("look", true)]);
    assert_eq!(files_of(&log, 0), ["/a.png"], "what the program says it holds is what the row holds");
}

#[test]
fn a_first_message_that_is_held_back_goes_first_among_those_that_wait() {
    // The program puts a message that it holds back at the front of its queue (`hold_for_room`), and the rows that wait are the queue's order.
    let mut log = on_its_way();
    log.apply(Event::Early { text: "first".into() });
    log.apply(queued("second"));
    log.apply(queued("first"));
    assert_eq!(messages(&log), [("first", true), ("second", true)], "{:?}", log.items);
}

#[test]
fn a_second_message_in_the_words_of_the_first_is_a_message_of_its_own() {
    let mut log = on_its_way();
    log.apply(Event::Early { text: "ok".into() });
    log.apply(queued("ok"));
    log.apply(queued("ok"));
    assert_eq!(messages(&log), [("ok", true), ("ok", true)], "the first words were taken once: the person said it twice");
}

#[test]
fn the_row_that_was_said_into_a_call_is_that_still_when_it_waits() {
    let mut log = on_its_way();
    log.put_early("hello".into(), Vec::new());
    log.mark_spoken_row(0);
    assert!(log.is_spoken_row(0));
    log.apply(queued("hello"));
    assert_eq!(messages(&log), [("hello", true)]);
    assert!(log.is_spoken_row(0), "it was said into a call, and it is the same words");
}

#[test]
fn words_that_the_agent_told_are_no_first_words_that_wait_and_the_same_words_again_are_a_message_of_their_own() {
    let mut log = log_of(vec![hello(), user("continue"), Event::Started, working()]);
    assert_eq!(log.early_row(), None);
    log.apply(queued("continue"));
    assert_eq!(messages(&log), [("continue", false), ("continue", true)], "{:?}", log.items);
}

// ---- a message that was taken into the turn and came back ------------------------------------------------------------------------------------

#[test]
fn a_message_that_says_the_words_of_one_taken_into_the_turn_is_taken_for_that_one_coming_back_and_goes_to_the_front_of_those_that_wait() {
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), queued("also"), queued("then")]);
    // "then" is sent now: the program moves it first and begins it in the turn that goes on, which is a steer.
    log.apply(Event::QueueMoved { from: 1, to: 0 });
    log.apply(Event::Started);
    assert!(log.was_steered(1), "its row says that it was taken into the turn: {:?}", log.items);
    assert_eq!(messages(&log), [("start", false), ("then", false), ("also", true)]);
    // The agent did not take it: the program tells it again as one that waits, and it is the first of them again.
    log.apply(queued("then"));
    assert_eq!(messages(&log), [("start", false), ("then", true), ("also", true)], "one row for it, not two: {:?}", log.items);
    assert!(!log.was_steered(1), "it is no longer in the turn");
}

#[test]
fn a_message_that_was_taken_into_a_turn_that_began_with_no_message_of_the_persons_goes_back_to_the_queue() {
    // A report of a helper woke the agent: the turn has no message of the person's, and the first that it has is the one that was steered into it.
    let mut log = log_of(vec![hello(), Event::Started, working(), queued("go on")]);
    log.apply(Event::Started);
    assert!(log.was_steered(0), "{:?}", log.items);
    assert_eq!(messages(&log), [("go on", false)]);
    log.apply(queued("go on"));
    assert_eq!(messages(&log), [("go on", true)], "not a row in the turn and another that waits: {:?}", log.items);
    assert!(!log.was_steered(0));
    // It is taken up again, and is the message that begins the next turn.
    log.apply(done());
    log.apply(Event::Started);
    assert_eq!(messages(&log), [("go on", false)]);
}

#[test]
fn the_first_message_of_a_turn_is_not_the_one_that_came_back_unless_it_was_taken_into_the_turn() {
    // The same words as the message that began the turn, said again while it goes on, are a message of their own.
    let mut log = log_of(vec![hello(), user("continue"), Event::Started, working(), queued("continue")]);
    assert_eq!(messages(&log), [("continue", false), ("continue", true)], "{:?}", log.items);
    assert!(!log.was_steered(0));
}

#[test]
fn a_message_that_says_the_words_of_an_earlier_turn_is_a_message_of_its_own() {
    // A message was taken into the first turn, and the turn is over: the same words said now are said anew, and the row in the turn that is over stays.
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), queued("go"), Event::Started, said_event("ok"), done()]);
    assert!(log.was_steered(1), "{:?}", log.items);
    log.apply(queued("go"));
    assert_eq!(messages(&log), [("start", false), ("go", false), ("go", true)], "{:?}", log.items);
}

#[test]
fn a_message_in_the_words_of_one_taken_into_the_turn_with_other_files_is_a_message_of_its_own() {
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), queued_with("look", &["/a.png"]), Event::Started]);
    assert!(log.was_steered(1), "{:?}", log.items);
    log.apply(queued_with("look", &["/b.png"]));
    assert_eq!(messages(&log), [("start", false), ("look", false), ("look", true)], "other files, so another message: {:?}", log.items);
    assert_eq!(files_of(&log, 1), ["/a.png"]);
    assert_eq!(files_of(&log, 2), ["/b.png"]);
    // The one that was steered comes back in its own files: it is that row, and the other waits behind it.
    log.apply(queued_with("look", &["/a.png"]));
    assert_eq!(messages(&log), [("start", false), ("look", true), ("look", true)], "{:?}", log.items);
    assert_eq!(files_of(&log, 1), ["/a.png"], "the one that came back is first");
    assert_eq!(files_of(&log, 2), ["/b.png"]);
}

#[test]
fn two_messages_that_wait_in_the_same_words_are_two_rows() {
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), queued("ok"), queued("ok")]);
    assert_eq!(messages(&log), [("start", false), ("ok", true), ("ok", true)], "{:?}", log.items);
}
