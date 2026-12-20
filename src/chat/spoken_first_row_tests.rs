//! Where the words of a call that is on begin (`ChatLog::first_spoken_row_in`): the first message that THIS call said, at or after the row that the call began after, and never a message that was
//! written, work that the agent did before the person spoke, or a message that an earlier call said and the agent told only after this one began. The answer comes from the names of the rows of what
//! was said and the number of the call that said each (`spoken_rows.rs`); a row whose call is not known is the words of no call.

use super::spoken_rows::{Exchange, MOST_KEPT};
use super::*;
use crate::testkit::small::{log_of, said_event, user};

/// The numbers of two calls, the one that ended and the one that is on (`Call::0`).
const EARLIER: u64 = 41;
const THIS: u64 = 42;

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

/// The agent tells a message of the person's and answers it whole.
fn a_turn(log: &mut ChatLog, words: &str) {
    tell(log, [user(words), Event::Started, said_event("ok"), done()]);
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
    assert_eq!(log.first_spoken_row_in(THIS, began), None, "no row stands after the one that the call began at");
    // The person writes in the Thread, and the agent runs a tool and answers, before anything is said.
    tell(&mut log, [user("and the docs"), Event::Started]);
    tell(&mut log, a_tool_runs());
    tell(&mut log, [said_event("Done."), done()]);
    assert_eq!(log.first_spoken_row_in(THIS, began), None, "what was written and what the agent did are no words of a call in which nothing was said");
    // Then the person speaks: the row is a message of the person's like any other until the Thread keeps that it was said into a call.
    tell(&mut log, [user("now by voice"), Event::Started, said_event("Heard."), done()]);
    assert_eq!(log.first_spoken_row_in(THIS, began), None, "nothing says that the message was spoken");
    log.keep_spoken_in(&[(3, THIS)]);
    let spoken = row_of(&log, "now by voice");
    assert_eq!(log.first_spoken_row_in(THIS, began), Some(spoken), "the words begin at the first message that was said");
    assert!(row_of(&log, "and the docs") < spoken, "the message that was written stands before it");
    // What comes after it does not move it.
    tell(&mut log, [user("and the lint"), Event::Started, said_event("Clean."), done()]);
    tell(&mut log, [user("by voice again"), Event::Started, said_event("Yes."), done()]);
    log.keep_spoken_in(&[(5, THIS)]);
    assert_eq!(log.first_spoken_row_in(THIS, began), Some(spoken), "a written message and a spoken one after it leave it where it is");
    assert_eq!(log.first_spoken_row_in(THIS, spoken + 1), Some(row_of(&log, "by voice again")), "asked from after the first, it is the next spoken one: the written message between is passed by");
    assert_eq!(log.first_spoken_row_in(THIS, log.items.len()), None, "past the last row there is nothing");
    assert_eq!(log.first_spoken_row_in(THIS, log.items.len() + 7), None, "and far past it as well");
}

#[test]
fn a_message_that_an_earlier_call_said_is_no_words_of_the_call_that_is_on() {
    let mut log = log_of(vec![hello(), user("said in the call before"), Event::Started, said_event("ok"), done()]);
    log.keep_spoken_in(&[(1, EARLIER)]);
    let began = log.items.len();
    assert_eq!(log.first_spoken_row_in(THIS, began), None, "the call that is on has said nothing: what an earlier one said stands before it");
    a_turn(&mut log, "said now");
    log.keep_spoken_in(&[(2, THIS)]);
    assert_eq!(log.first_spoken_row_in(THIS, began), Some(row_of(&log, "said now")));
    // Mended to the new fact: asked from the first row, the answer was the earlier call's message for any call that asked; it is the first message of the call that asks.
    assert_eq!(log.first_spoken_row_in(THIS, 0), Some(row_of(&log, "said now")), "asked from the first row, it is still the call's own: the message of the call before is passed by");
    assert_eq!(log.first_spoken_row_in(EARLIER, 0), Some(row_of(&log, "said in the call before")), "and it is the first of the call that said it");
}

#[test]
fn a_message_said_for_a_place_behind_a_turn_is_words_of_the_call_and_one_that_was_taken_back_is_not() {
    let mut log = log_of(vec![hello(), user("typed"), Event::Started, working()]);
    let began = crate::chat::rows_end(&log.items).0;
    log.apply(queued("spoken"));
    log.keep_spoken_in(&[(2, THIS)]);
    assert_eq!(log.first_spoken_row_in(THIS, began), Some(row_of(&log, "spoken")), "it waits at the end of the rows and is the first that the call said");
    log.apply(Event::Unqueued { at: 0 });
    assert_eq!(log.first_spoken_row_in(THIS, began), None, "the message was taken back: its row is gone, and no other row is taken for it");
}

#[test]
fn the_words_of_an_earlier_call_that_the_agent_tells_after_this_one_began_are_not_the_first_words_of_this_one() {
    // The earlier call said a message, the line read it, and the agent has not told it yet when the next call begins.
    let mut log = log_of(vec![hello()]);
    let began = log.items.len();
    // The agent tells it now, before the call that is on has said a word: it stands after the row that this call began at.
    a_turn(&mut log, "said in the call before");
    log.keep_spoken_in(&[(1, EARLIER)]);
    assert_eq!(log.first_spoken_row_in(THIS, began), None, "it is the words of the call before: this one has said nothing, and no place is guessed");
    assert_eq!(log.first_spoken_row_in(EARLIER, began), Some(row_of(&log, "said in the call before")), "to the call that said it, it is still its own");
    // The call that is on speaks: its words begin at its own message, and not at the late one that stands before it.
    a_turn(&mut log, "said in this call");
    log.keep_spoken_in(&[(2, THIS)]);
    let own = row_of(&log, "said in this call");
    assert!(row_of(&log, "said in the call before") < own, "the late message stands before the call's own");
    assert_eq!(log.first_spoken_row_in(THIS, began), Some(own), "the words of this call begin at its own first message");
    // The late message is told again, as the Thread looks at it at every sync: nothing moves.
    log.keep_spoken_in(&[(1, EARLIER), (2, THIS)]);
    assert_eq!(log.first_spoken_row_in(THIS, began), Some(own));
}

#[test]
fn a_message_that_no_call_is_known_to_have_said_is_the_words_of_no_call() {
    let mut log = log_of(vec![hello()]);
    let began = log.items.len();
    a_turn(&mut log, "by voice, from a file or a telling again");
    // The Thread knows that it was spoken (a turn that began from it is a spoken turn), and no more.
    log.keep_spoken(&[1]);
    let at = row_of(&log, "by voice, from a file or a telling again");
    assert!(log.is_spoken_row(at), "it is a spoken message");
    assert!(log.spoken_turn(), "and the turn that began from it is a spoken turn: that is what the name is for");
    assert_eq!(log.first_spoken_row_in(THIS, began), None, "it could be the late message of a call before as well, so it is not this call's");
    assert_eq!(log.first_spoken_row_in(EARLIER, began), None, "and it is not the earlier call's either");
    // A message of a call that is noted afterwards is found, and the unknown one is still passed by.
    a_turn(&mut log, "said in this call");
    log.keep_spoken_in(&[(2, THIS)]);
    assert_eq!(log.first_spoken_row_in(THIS, began), Some(row_of(&log, "said in this call")));
}

#[test]
fn a_message_is_one_calls_and_noting_it_for_another_changes_nothing() {
    let mut log = log_of(vec![hello()]);
    a_turn(&mut log, "said in the call before");
    log.keep_spoken_in(&[(1, EARLIER)]);
    log.keep_spoken_in(&[(1, THIS)]);
    assert_eq!(log.first_spoken_row_in(THIS, 0), None, "the call that said it first keeps it: the one after never takes its words");
    assert_eq!(log.first_spoken_row_in(EARLIER, 0), Some(row_of(&log, "said in the call before")));
}

#[test]
fn a_place_that_no_row_stands_at_is_let_be_and_names_nothing() {
    let mut log = log_of(vec![hello()]);
    a_turn(&mut log, "only message");
    log.keep_spoken_in(&[(0, THIS), (2, THIS), (9, THIS)]);
    assert!(log.spoken.is_empty() && log.spoken_in.is_empty(), "the place 0 is none, and 2 and 9 have no row");
    assert_eq!(log.first_spoken_row_in(THIS, 0), None);
}

#[test]
fn a_session_that_is_told_again_keeps_which_messages_were_spoken_and_not_which_call_said_them() {
    let mut log = log_of(vec![hello(), user("typed first"), Event::Started, said_event("ok"), done(), user("spoken"), Event::Started]);
    log.keep_spoken_in(&[(2, THIS)]);
    assert_eq!(log.first_spoken_row_in(THIS, 0), Some(row_of(&log, "spoken")));
    // Another window comes up over the same Thread and asks for it again: the rows are made again, with the names gone, and the session names the spoken ones again by their place.
    tell(&mut log, [Event::Reset, hello(), user("typed first"), said_event("ok"), user("spoken"), said_event("on it")]);
    assert!(log.spoken_in.is_empty(), "the names of the call are gone with the rows");
    log.apply(Event::Resumed { loaded: true, told: 5 });
    assert!(log.is_spoken_row(row_of(&log, "spoken")), "the row is named as a spoken one again");
    assert_eq!(log.first_spoken_row_in(THIS, 0), None, "and the number of the call is not carried: the words of no call are found there");
}

#[test]
fn only_the_newest_rows_keep_their_call() {
    let mut log = log_of(vec![hello()]);
    for n in 1..=MOST_KEPT + 6 {
        a_turn(&mut log, &format!("said {n}"));
        log.keep_spoken_in(&[(n, THIS)]);
    }
    assert_eq!(log.spoken_in.len(), MOST_KEPT, "no more than are of use");
    assert_eq!(log.first_spoken_row_in(THIS, 0), Some(row_of(&log, "said 7")), "the six oldest have let go of their call, and the newest are found");
}

#[test]
fn what_a_call_said_and_the_last_words_the_agent_answered_to_each_are_read_from_the_rows_and_nothing_typed_is_taken_for_it() {
    let mut log = log_of(vec![hello()]);
    let began = log.items.len();
    tell(&mut log, [user("typed first"), Event::Started, said_event("Sure."), done()]);
    // Said into this call; the agent says something on the way and then what it found, and the last words are the reply.
    tell(&mut log, [user("check the notes"), Event::Started, said_event("Looking."), said_event("The notes are fine."), done()]);
    tell(&mut log, [user("typed in the middle"), Event::Started, said_event("Typed answer."), done()]);
    // Said into this call and not answered yet; and said into the call before it, whose answer is told late.
    tell(&mut log, [user("and the lexer"), Event::Started]);
    tell(&mut log, [user("said before"), Event::Started, said_event("Late."), done()]);
    log.keep_spoken_in(&[(2, THIS), (4, THIS), (5, EARLIER)]);
    let said = |words: &str, reply: Option<&str>| Exchange { said: words.into(), reply: reply.map(str::to_string) };
    assert_eq!(
        log.spoken_exchanges_in(THIS, began),
        [said("check the notes", Some("The notes are fine.")), said("and the lexer", None)],
        "a typed message, the answer to it and a message of another call are no part of it"
    );
    assert_eq!(log.spoken_exchanges_in(EARLIER, began), [said("said before", Some("Late."))], "the call before it has its own, wherever the agent told it");
    assert!(log.spoken_exchanges_in(THIS + 1, began).is_empty(), "a call that said nothing has none");
    assert!(log.spoken_exchanges_in(THIS, log.items.len()).is_empty(), "and none stands after the last row");
}
