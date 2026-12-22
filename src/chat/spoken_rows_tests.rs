//! Which turn of a Thread was asked for in speech (`spoken_rows.rs`): the answer comes from the names of the rows of the messages that were said into a call, and is the same whether the call is on, over, or
//! never asked: nothing here knows of a call. A place is a number among the messages of the person's that the agent has been told, as the book of what was said counts them.

use super::queue_join::Words;
use super::spoken_rows::MOST_KEPT;
use super::*;
use crate::testkit::small::{log_of, said_event, user};

fn queued(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

fn working() -> Event {
    Event::Working { doing: Some("reading".into()), secs: 1 }
}

fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

fn words(text: &str) -> Words {
    Words { text: text.into(), files: Vec::new() }
}

/// Whether any row of the Thread is one that was said into a call.
fn any_row_is_spoken(log: &ChatLog) -> bool {
    (0..log.items.len()).any(|at| log.is_spoken_row(at))
}

#[test]
fn a_turn_that_began_from_a_spoken_message_is_spoken_while_it_goes_on_and_after_it_is_over() {
    let mut log = log_of(vec![hello(), user("check the notes"), Event::Started]);
    assert!(!log.spoken_turn(), "nothing was said into a call");
    log.keep_spoken(&[1]);
    assert!(log.spoken_turn());
    log.apply(working());
    assert!(log.spoken_turn(), "a tool of the agent that comes while it works is of the turn that was asked for");
    log.apply(done());
    assert!(log.spoken_turn(), "and one that comes a little late is too, for no other message has begun a turn");
}

#[test]
fn a_message_that_begins_the_next_turn_makes_it_the_next_ones_and_one_that_waits_is_no_turn_yet() {
    let mut log = log_of(vec![hello(), user("check the notes"), Event::Started]);
    log.keep_spoken(&[1]);
    log.apply(queued("and the lexer"));
    assert!(log.spoken_turn(), "a message that waits behind the turn is no turn: the turn that goes on is the spoken one's");
    log.apply(done());
    assert!(log.spoken_turn(), "the turn is over and the next one has not begun");
    log.apply(Event::Started);
    assert!(!log.spoken_turn(), "the message that waited began the turn that goes on, and it was typed");
    log.apply(done());
    log.apply(user("another"));
    log.apply(Event::Started);
    assert!(!log.spoken_turn(), "and a message that is fresh stands where nothing was said into a call");
}

#[test]
fn a_spoken_message_that_waits_behind_a_typed_turn_begins_a_spoken_turn_only_when_it_is_taken_up() {
    let mut log = log_of(vec![hello(), user("typed"), Event::Started, working(), queued("spoken")]);
    log.keep_spoken(&[2]);
    assert!(!log.spoken_turn(), "the turn that is at work is the typed message's, and what it asks is asked in writing");
    log.apply(done());
    assert!(!log.spoken_turn(), "the spoken one has not begun a turn");
    log.apply(Event::Started);
    assert!(log.spoken_turn(), "now it has");
}

#[test]
fn a_spoken_message_that_was_taken_into_the_turn_makes_the_turn_spoken_and_one_that_goes_back_keeps_what_it_was() {
    // The agent takes a message that waited into the turn that goes on (a steer); where the steer fails the message goes back to the queue as a row made again.
    let mut log = log_of(vec![hello(), user("typed"), Event::Started, working(), queued("spoken")]);
    log.keep_spoken(&[2]);
    log.apply(Event::Started);
    assert!(log.spoken_turn(), "the turn took the spoken words in");
    // Mended to the NEW fact: the program says that the steer came back by an event of its own, and a `User` that waits is a message of its own.
    log.apply(Event::SteerGivenBack { text: "spoken".into(), files: Vec::new() });
    assert!(!log.spoken_turn(), "it is back in the queue: the turn is the typed message's again");
    log.apply(done());
    log.apply(Event::Started);
    assert!(log.spoken_turn(), "and when it is taken up it is still the words that were said into a call");
}

#[test]
fn the_same_words_typed_again_while_a_spoken_message_is_in_the_turn_are_a_message_of_their_own() {
    let mut log = log_of(vec![hello(), user("typed"), Event::Started, working(), queued("spoken")]);
    log.keep_spoken(&[2]);
    log.apply(Event::Started);
    assert!(log.spoken_turn(), "the turn took the spoken words in");
    log.apply(queued("spoken"));
    assert!(log.spoken_turn(), "the words typed again are no steer that came back: the turn keeps the words that were said into a call");
    log.apply(done());
    log.apply(Event::Started);
    assert!(!log.spoken_turn(), "and the message that waited and begins the next turn was typed");
}

#[test]
fn lines_that_wait_and_are_combined_or_split_are_still_the_words_that_were_said_and_never_more() {
    let mut log = log_of(vec![hello(), user("typed"), Event::Started, working(), queued("spoken"), queued("typed too")]);
    log.keep_spoken(&[2]);
    log.apply(Event::QueueReplaced { at: 0, count: 2, with: vec![words("spoken\n\ntyped too")] });
    log.apply(done());
    log.apply(Event::Started);
    assert!(log.spoken_turn(), "the one line that took the place of the two has words that were said into a call");

    let mut split = log_of(vec![hello(), user("typed"), Event::Started, working(), queued("spoken and more")]);
    split.keep_spoken(&[2]);
    split.apply(Event::QueueReplaced { at: 0, count: 1, with: vec![words("spoken"), words("and more")] });
    split.apply(done());
    split.apply(Event::Started);
    assert!(split.spoken_turn(), "the first of the lines that the one was split in is those words");
    split.apply(done());
    split.apply(Event::Started);
    assert!(split.spoken_turn(), "and so is the second");

    // A pair of typed lines that is combined is typed, whatever the turn before it was.
    let mut typed = log_of(vec![hello(), user("spoken first"), Event::Started, working(), queued("one"), queued("two")]);
    typed.keep_spoken(&[1]);
    typed.apply(Event::QueueReplaced { at: 0, count: 2, with: vec![words("one\n\ntwo")] });
    typed.apply(done());
    typed.apply(Event::Started);
    assert!(!typed.spoken_turn(), "no row of the pair was said into a call");
}

#[test]
fn a_message_that_was_taken_back_leaves_nothing_for_the_one_that_stands_at_its_place() {
    let mut log = log_of(vec![hello(), user("typed"), Event::Started, working(), queued("spoken")]);
    log.keep_spoken(&[2]);
    log.apply(Event::Unqueued { at: 0 });
    log.apply(done());
    log.apply(user("typed again"));
    log.apply(Event::Started);
    assert!(!log.spoken_turn(), "the new message stands where the spoken one stood, and is not it");
    assert!(!any_row_is_spoken(&log), "a name is of a row, and no row that stands is the one that went");
    log.keep_spoken(&[2]);
    assert!(log.spoken_turn(), "the new message's row is a row like any other, and takes the name when it is said into a call");
}

#[test]
fn a_cut_of_the_rows_takes_the_names_of_what_it_cuts() {
    let mut log = log_of(vec![hello(), user("spoken"), Event::Started, said_event("ok"), done()]);
    log.keep_spoken(&[1]);
    assert!(log.spoken_turn());
    let cut = log.items.iter().position(|item| matches!(item, Item::User { .. })).expect("the message is a row");
    log.apply(Event::Truncated { keep: cut });
    assert!(!log.spoken_turn(), "the rows that the cut left have no spoken message");
    log.apply(user("typed"));
    log.apply(Event::Started);
    assert!(!log.spoken_turn());
    assert!(!any_row_is_spoken(&log));
}

#[test]
fn what_a_session_tells_of_its_history_is_no_spoken_message_unless_the_thread_kept_it_so() {
    // A window that comes up over a session finds its rows told from the beginning: no row of them was said here, and none of them is a turn that goes on.
    let mut log = log_of(vec![hello(), user("spoken once"), said_event("ok"), done(), user("typed after"), said_event("ok"), done(), Event::Resumed { loaded: true, told: 6 }]);
    assert!(!log.spoken_turn(), "nothing was said into a call in this window");
    log.apply(user("typed now"));
    log.apply(Event::Started);
    assert!(!log.spoken_turn());
    // A message that the book kept from before the window ended (it was said into a call and the rows did not show it yet) is shown by the replay: its row is a row of the history, and it is the
    // turn that the Thread goes on in where no other message has begun one.
    let mut told = log_of(vec![hello(), user("typed first"), said_event("ok"), done(), user("said into a call"), said_event("on it"), Event::Resumed { loaded: true, told: 5 }]);
    told.keep_spoken(&[2]);
    assert!(told.spoken_turn(), "the last message of the history is the spoken one's, and its turn is not over");
    told.apply(done());
    told.apply(user("typed after"));
    told.apply(Event::Started);
    assert!(!told.spoken_turn(), "and a message that is said after it begins another");
}

#[test]
fn a_session_that_is_told_again_while_a_spoken_turn_goes_on_goes_on_with_the_turn_still_the_spoken_ones() {
    let mut log = log_of(vec![hello(), user("typed first"), Event::Started, said_event("ok"), done(), user("spoken"), Event::Started]);
    log.keep_spoken(&[2]);
    assert!(log.spoken_turn());
    // Another window comes up over the same Thread and asks for it again: the rows are made again, with the names gone.
    for event in [Event::Reset, hello(), user("typed first"), said_event("ok"), user("spoken"), said_event("on it")] {
        log.apply(event);
    }
    assert!(log.spoken.is_empty(), "no row has a name before the session has told its rows");
    log.apply(Event::Resumed { loaded: true, told: 5 });
    assert!(log.spoken_turn(), "the second message that the session told is the one that was said into a call, as it was before");
    log.apply(Event::Working { doing: Some("reading".into()), secs: 1 });
    log.apply(done());
    assert!(log.spoken_turn(), "and a tool that comes after the telling is of the turn that goes on");
    log.apply(user("typed next"));
    log.apply(Event::Started);
    assert!(!log.spoken_turn(), "until a message that is typed begins another turn");
}

#[test]
fn what_was_said_in_one_session_is_not_taken_through_the_telling_of_another() {
    let mut log = log_of(vec![hello(), user("spoken"), Event::Started]);
    log.keep_spoken(&[1]);
    let other = Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) };
    for event in [Event::Reset, other, user("typed in the other"), said_event("ok"), Event::Resumed { loaded: true, told: 2 }] {
        log.apply(event);
    }
    assert!(!log.spoken_turn(), "the other session's first message is no message that was said into a call");
    // A session that tells no rows has nothing to name, and what was taken through the telling is let go of.
    let mut none = log_of(vec![hello(), user("spoken"), Event::Started]);
    none.keep_spoken(&[1]);
    for event in [Event::Reset, hello(), Event::Resumed { loaded: false, told: 0 }, user("typed"), Event::Started] {
        none.apply(event);
    }
    assert!(!none.spoken_turn());
    assert!(none.spoken_again.is_none(), "nothing is kept for a telling that never comes");
    // Another agent that takes the place of the first and names no session: what was said to the first is not taken through to it.
    let mut switched = log_of(vec![hello(), user("spoken"), Event::Started]);
    switched.keep_spoken(&[1]);
    let other_agent = Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: None };
    for event in [Event::Reset, other_agent, user("typed to the other agent"), said_event("ok"), Event::Resumed { loaded: true, told: 2 }] {
        switched.apply(event);
    }
    assert!(!switched.spoken_turn(), "the agent that took the place has a first message of its own");
}

#[test]
fn the_row_that_was_put_before_the_agent_was_up_is_not_counted_among_the_places() {
    let mut log = log_of(vec![hello()]);
    log.put_early("typed before the agent was up".into(), Vec::new());
    log.apply(queued("spoken"));
    let early = log.early_row().expect("the first words stand as a row that waits for the agent to tell them");
    log.keep_spoken(&[1]);
    assert!(!log.is_spoken_row(early), "the first place is the first message that the agent has been told, and this one has not");
    assert!(log.is_spoken_row(early + 1), "it is the one that waits behind");
}

#[test]
fn a_thread_keeps_the_newest_of_what_was_said_into_a_call_and_no_more() {
    let mut log = log_of(vec![hello()]);
    for place in 1..=MOST_KEPT + 6 {
        log.apply(user(&format!("words {place}")));
        log.keep_spoken(&[place]);
    }
    assert_eq!(log.spoken.len(), MOST_KEPT, "the names that are of use are bounded");
    assert!(log.spoken_turn(), "and the newest is among them");
}
