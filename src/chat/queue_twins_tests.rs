//! A message that waits is a message of its own whatever words it has: the same words said twice are two rows, and a window never takes one message for another by what the rows say. Only the program can
//! say that a row stands for a message that it tells: the first message that it holds back is the row that stood for it before the agent was up (`Event::Early`), and a message that a steer gave back is
//! the row that the steer made, which it says by an event of its own (`Event::SteerGivenBack`, told by `Engine::give_back_steer`) and which the window finds by its mark (`ChatLog::was_steered`) and not by
//! its words alone. A message said again while the first of those words was taken into the turn (a steer, or the agent took it up) is a new row that waits, and it stays a row of its own.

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

fn given_back(text: &str) -> Event {
    given_back_with(text, &[])
}

fn given_back_with(text: &str, files: &[&str]) -> Event {
    Event::SteerGivenBack { text: text.into(), files: files.iter().map(|file| file.to_string()).collect() }
}

fn report(said: &str) -> Event {
    Event::Report { pane: 7, name: "helper".into(), state: crate::wire::AgentState::Done, said: said.into() }
}

/// The messages of the person's and the reports of helpers, in the order of the rows: `said:` for a message that was begun, `waits:` for one that waits, `report:` for a helper.
fn shape(log: &ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::User { text, queued: false, .. } => Some(format!("said:{text}")),
            Item::User { text, queued: true, .. } => Some(format!("waits:{text}")),
            Item::Report { said, .. } => Some(format!("report:{said}")),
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

/// "then" waits behind "also" and is sent now: the program moves it first and begins it in the turn that goes on, which is a steer.
fn steered_then() -> ChatLog {
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), queued("also"), queued("then")]);
    log.apply(Event::QueueMoved { from: 1, to: 0 });
    log.apply(Event::Started);
    assert!(log.was_steered(1), "its row says that it was taken into the turn: {:?}", log.items);
    assert_eq!(messages(&log), [("start", false), ("then", false), ("also", true)]);
    log
}

#[test]
fn a_message_that_a_steer_gave_back_goes_to_the_front_of_those_that_wait() {
    let mut log = steered_then();
    // Mended to the NEW fact: a `User` that waits was taken for the steer that came back when it said the same words. The program now says that the steer came back by an event of its own.
    // The agent did not take it: it is the first of the messages that wait again.
    log.apply(given_back("then"));
    assert_eq!(messages(&log), [("start", false), ("then", true), ("also", true)], "one row for it, not two: {:?}", log.items);
    assert!(!log.was_steered(1), "it is no longer in the turn");
}

#[test]
fn the_same_words_said_again_after_a_steer_that_the_agent_took_are_a_message_of_their_own() {
    let mut log = steered_then();
    let steered = log.items.id_of(1).expect("the row of the turn has a name");
    // The agent took "then" into the turn. The person says the same words once more: a message that waits, behind the others, and the row of the turn stays as it is.
    log.apply(queued("then"));
    assert_eq!(messages(&log), [("start", false), ("then", false), ("also", true), ("then", true)], "two rows: {:?}", log.items);
    assert!(log.was_steered(1), "the row that the turn took in is still that row");
    assert_eq!(log.items.place_of(steered), Some(1), "and it was not made again");
}

#[test]
fn a_message_that_a_steer_gave_back_is_the_row_that_the_steer_made_and_not_the_one_that_says_the_same_and_waits() {
    let mut log = steered_then();
    let steered = log.items.id_of(1).expect("the row of the turn has a name");
    // The person says "then" again while the steer is in flight, and the steer is given back after that.
    log.apply(queued("then"));
    let said_again = log.items.id_of(3).expect("the new row has a name");
    log.apply(given_back("then"));
    assert_eq!(messages(&log), [("start", false), ("then", true), ("also", true), ("then", true)], "three rows that wait: {:?}", log.items);
    assert_eq!(log.items.place_of(said_again), Some(3), "the message that was said again is the row that it was, behind the rest");
    // Mended to the NEW fact: the row of the turn is the row that waits first, with its name (it was made again, with another name, before).
    assert_eq!(log.items.place_of(steered), Some(1), "the row of the turn goes back where the queue holds it, first, and is the same row");
    assert!(!log.was_steered(1));
}

#[test]
fn a_message_that_the_agent_took_up_while_a_turn_goes_on_and_the_same_words_said_again_are_two_messages() {
    // A message that waits is begun while the turn that is at work goes on (omp takes up what it holds behind its turn): the Thread is told it as the turn is told a steer.
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), queued("later")]);
    log.apply(Event::Started);
    assert!(log.was_steered(1), "{:?}", log.items);
    log.apply(queued("later"));
    assert_eq!(messages(&log), [("start", false), ("later", false), ("later", true)], "{:?}", log.items);
    assert!(log.was_steered(1));
    // The turn is over and the message that waits begins the next one, and is no steer.
    log.apply(done());
    log.apply(Event::Started);
    assert_eq!(messages(&log), [("start", false), ("later", false), ("later", false)], "{:?}", log.items);
    let begun = log.items.as_slice().iter().rposition(|item| matches!(item, Item::User { .. })).expect("the message that begins the turn");
    assert!(!log.was_steered(begun), "a message that begins a turn was taken into none: {:?}", log.items);
}

#[test]
fn a_message_that_was_taken_into_a_turn_that_began_with_no_message_of_the_persons_goes_back_to_the_queue() {
    // A report of a helper woke the agent: the turn has no message of the person's, and the first that it has is the one that was steered into it.
    let mut log = log_of(vec![hello(), Event::Started, working(), queued("go on")]);
    log.apply(Event::Started);
    assert!(log.was_steered(0), "{:?}", log.items);
    assert_eq!(messages(&log), [("go on", false)]);
    // Mended to the NEW fact: the program says that the steer came back by an event of its own, and no longer by a message that waits in the same words.
    log.apply(given_back("go on"));
    assert_eq!(messages(&log), [("go on", true)], "not a row in the turn and another that waits: {:?}", log.items);
    assert!(!log.was_steered(0));
    // It is taken up again, and is the message that begins the next turn.
    log.apply(done());
    log.apply(Event::Started);
    assert_eq!(messages(&log), [("go on", false)]);
}

#[test]
fn the_same_words_said_again_in_a_turn_that_began_with_a_steered_message_are_a_message_of_their_own() {
    let mut log = log_of(vec![hello(), Event::Started, working(), queued("go on")]);
    log.apply(Event::Started);
    assert!(log.was_steered(0), "{:?}", log.items);
    log.apply(queued("go on"));
    assert_eq!(messages(&log), [("go on", false), ("go on", true)], "{:?}", log.items);
    assert!(log.was_steered(0), "the first row is still the one that was taken in");
}

#[test]
fn the_first_message_of_a_turn_is_not_the_one_that_came_back_unless_it_was_taken_into_the_turn() {
    // The same words as the message that began the turn, said again while it goes on, are a message of their own.
    let mut log = log_of(vec![hello(), user("continue"), Event::Started, working(), queued("continue")]);
    assert_eq!(messages(&log), [("continue", false), ("continue", true)], "{:?}", log.items);
    assert!(!log.was_steered(0));
    // A steer that is given back, in the words of the message that began the turn, when no row of the turn was taken in: the row that began it stays, and the message waits.
    let mut alone = log_of(vec![hello(), user("continue"), Event::Started, working()]);
    alone.apply(given_back("continue"));
    assert_eq!(messages(&alone), [("continue", false), ("continue", true)], "{:?}", alone.items);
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
    // The one that was steered comes back in its own files (mended to the NEW fact: by the event of its own): it is that row, and the other waits behind it.
    log.apply(given_back_with("look", &["/a.png"]));
    assert_eq!(messages(&log), [("start", false), ("look", true), ("look", true)], "{:?}", log.items);
    assert_eq!(files_of(&log, 1), ["/a.png"], "the one that came back is first");
    assert_eq!(files_of(&log, 2), ["/b.png"]);
}

#[test]
fn two_messages_that_wait_in_the_same_words_are_two_rows() {
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), queued("ok"), queued("ok")]);
    assert_eq!(messages(&log), [("start", false), ("ok", true), ("ok", true)], "{:?}", log.items);
}

#[test]
fn two_messages_in_the_same_words_that_were_both_taken_into_the_turn_come_back_one_row_at_a_time() {
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), queued("ok"), Event::Started]);
    log.apply(queued("ok"));
    log.apply(Event::Started);
    assert_eq!(messages(&log), [("start", false), ("ok", false), ("ok", false)], "{:?}", log.items);
    assert!(log.was_steered(1) && log.was_steered(2), "{:?}", log.items);
    log.apply(given_back("ok"));
    assert_eq!(messages(&log), [("start", false), ("ok", false), ("ok", true)], "one of them waits again: {:?}", log.items);
    assert!(log.was_steered(1), "the other one is still in the turn");
    log.apply(given_back("ok"));
    assert_eq!(messages(&log), [("start", false), ("ok", true), ("ok", true)], "{:?}", log.items);
    assert!(!log.was_steered(1) && !log.was_steered(2));
}

#[test]
fn a_steer_that_is_given_back_while_no_row_of_the_turn_says_so_is_a_message_that_waits_and_takes_nothing_out() {
    // A Thread that was told the turn in part (the row of the steer is not among its rows) has no row to make again: the message waits, and the rows of the turn stay.
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), queued("also")]);
    log.apply(given_back("lost"));
    assert_eq!(messages(&log), [("start", false), ("lost", true), ("also", true)], "it is first among those that wait: {:?}", log.items);
}

#[test]
fn a_steer_that_is_given_back_with_no_mark_on_its_row_is_found_by_its_words_among_the_messages_after_the_first_of_the_turn() {
    // A Thread that was told again from the session's history has the rows of the turn and no mark of a steer on any of them.
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), user("and this")]);
    assert!(!log.was_steered(1), "{:?}", log.items);
    log.apply(given_back("and this"));
    assert_eq!(messages(&log), [("start", false), ("and this", true)], "{:?}", log.items);
}

#[test]
fn a_report_of_a_helper_keeps_its_place_between_the_turn_and_the_rows_that_wait_when_a_steer_comes_back() {
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), queued("also")]);
    // The agent takes "also" into the turn, a helper reports into the turn, and the person says "also" again.
    log.apply(Event::Started);
    log.apply(report("the helper is done"));
    log.apply(queued("also"));
    assert_eq!(shape(&log), ["said:start", "said:also", "report:the helper is done", "waits:also"], "{:?}", log.items);
    let said_again = log.items.id_of(3).expect("the new row has a name");
    // The steer is given back: its row waits again at the front of the queue, after the report that stands in the turn, and before the message that was said again.
    log.apply(given_back("also"));
    assert_eq!(shape(&log), ["said:start", "report:the helper is done", "waits:also", "waits:also"], "{:?}", log.items);
    assert_eq!(log.items.place_of(said_again), Some(3), "the message that was said again is still the last row");
    // A report that comes now stands before every row that waits.
    log.apply(report("the second helper is done"));
    assert_eq!(
        shape(&log),
        ["said:start", "report:the helper is done", "report:the second helper is done", "waits:also", "waits:also"],
        "{:?}",
        log.items
    );
}

#[test]
fn a_report_that_comes_while_a_steer_is_in_the_turn_does_not_take_the_place_of_the_row_that_goes_back() {
    let mut log = log_of(vec![hello(), user("start"), Event::Started, working(), queued("one"), queued("two")]);
    log.apply(Event::Started);
    log.apply(report("a helper is done"));
    log.apply(Event::Started);
    assert_eq!(shape(&log), ["said:start", "said:one", "report:a helper is done", "said:two"], "{:?}", log.items);
    // Both come back, the last first, as the program gives back what is in flight: the queue holds them in the order that they were said.
    log.apply(given_back("two"));
    log.apply(given_back("one"));
    assert_eq!(shape(&log), ["said:start", "report:a helper is done", "waits:one", "waits:two"], "{:?}", log.items);
}
