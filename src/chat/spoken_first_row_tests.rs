//! Where the words of a call that is on begin (`ChatLog::first_spoken_row_from`): the first message that was said into a call, at or after the row that the call began after, and never a message that was
//! written or work that the agent did before the person spoke. The answer comes from the names of the rows of what was said (`spoken_rows.rs`) and knows nothing of a call, as the answer to a
//! spoken turn does.

use super::*;
use crate::testkit::small::{log_of, said_event, user};

fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

fn working() -> Event {
    Event::Working { doing: Some("reading".into()), secs: 1 }
}

fn queued(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

/// What the agent tells when it runs a tool and the tool ends.
fn a_tool_runs() -> [Event; 2] {
    [
        Event::ToolBegan { id: "c1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "c1".into(), title: "cargo test".into(), ok: true, details: Vec::new(), stopped: false },
    ]
}

fn tell(log: &mut ChatLog, events: impl IntoIterator<Item = Event>) {
    for event in events {
        log.apply(event);
    }
}

/// The row of the message of the person's that says `words`.
fn row_of(log: &ChatLog, words: &str) -> usize {
    log.items.iter().position(|item| matches!(item, Item::User { text, .. } if text == words)).unwrap_or_else(|| panic!("{words:?} is a row of the Thread"))
}

#[test]
fn the_words_of_a_call_begin_at_the_first_message_said_into_it_and_not_at_what_was_written_or_run_before_it() {
    let mut log = log_of(vec![hello(), user("fix the build"), Event::Started, said_event("It is fixed."), done()]);
    // A call begins here: its words can only stand after the last row that the Thread has now.
    let began = log.items.len();
    assert_eq!(log.first_spoken_row_from(began), None, "no row stands after the one that the call began at");
    // The person writes in the Thread, and the agent runs a tool and answers, before anything is said.
    tell(&mut log, [user("and the docs"), Event::Started]);
    tell(&mut log, a_tool_runs());
    tell(&mut log, [said_event("Done."), done()]);
    assert_eq!(log.first_spoken_row_from(began), None, "what was written and what the agent did are no words of a call in which nothing was said");
    // Then the person speaks: the row is a message of the person's like any other until the Thread keeps that it was said into a call.
    tell(&mut log, [user("now by voice"), Event::Started, said_event("Heard."), done()]);
    assert_eq!(log.first_spoken_row_from(began), None, "nothing says that the message was spoken");
    log.keep_spoken(&[3]);
    let spoken = row_of(&log, "now by voice");
    assert_eq!(log.first_spoken_row_from(began), Some(spoken), "the words begin at the first message that was said");
    assert!(row_of(&log, "and the docs") < spoken, "the message that was written stands before it");
    // What comes after it does not move it.
    tell(&mut log, [user("and the lint"), Event::Started, said_event("Clean."), done()]);
    tell(&mut log, [user("by voice again"), Event::Started, said_event("Yes."), done()]);
    log.keep_spoken(&[5]);
    assert_eq!(log.first_spoken_row_from(began), Some(spoken), "a written message and a spoken one after it leave it where it is");
    assert_eq!(log.first_spoken_row_from(spoken + 1), Some(row_of(&log, "by voice again")), "asked from after the first, it is the next spoken one: the written message between is passed by");
    assert_eq!(log.first_spoken_row_from(log.items.len()), None, "past the last row there is nothing");
    assert_eq!(log.first_spoken_row_from(log.items.len() + 7), None, "and far past it as well");
}

#[test]
fn a_message_that_an_earlier_call_said_is_no_words_of_the_call_that_is_on() {
    let mut log = log_of(vec![hello(), user("said in the call before"), Event::Started, said_event("ok"), done()]);
    log.keep_spoken(&[1]);
    let began = log.items.len();
    assert_eq!(log.first_spoken_row_from(began), None, "the call that is on has said nothing: what an earlier one said stands before it");
    tell(&mut log, [user("said now"), Event::Started, said_event("ok"), done()]);
    log.keep_spoken(&[2]);
    assert_eq!(log.first_spoken_row_from(began), Some(row_of(&log, "said now")));
    assert_eq!(log.first_spoken_row_from(0), Some(row_of(&log, "said in the call before")), "asked from the first row, it is the earlier call's");
}

#[test]
fn a_message_said_for_a_place_behind_a_turn_is_words_of_the_call_and_one_that_was_taken_back_is_not() {
    let mut log = log_of(vec![hello(), user("typed"), Event::Started, working()]);
    let began = crate::chat::rows_end(&log.items).0;
    log.apply(queued("spoken"));
    log.keep_spoken(&[2]);
    assert_eq!(log.first_spoken_row_from(began), Some(row_of(&log, "spoken")), "it waits at the end of the rows and is the first that the call said");
    log.apply(Event::Unqueued { at: 0 });
    assert_eq!(log.first_spoken_row_from(began), None, "the message was taken back: its row is gone, and no other row is taken for it");
}
