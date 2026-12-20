//! What the list leaves out of a spoken call (`ChatLog::call_talk`): the messages that a known call handed over and the agent's short answer to each, while the strip or the line that the call left stands
//! for them, and nothing of what was done, asked, written or answered at length. A message that waits, one that another call said, and one that no call is known to have said are never among them.

use super::call_note::{self, Ended};
use super::*;
use crate::testkit::small::{log_of, said_event, user};

/// The numbers of two calls: the one that is on, and an earlier one.
const THIS: u64 = 42;
const EARLIER: u64 = 41;

fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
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

/// The row of the agent's words `words`.
fn said_at(log: &ChatLog, words: &str) -> usize {
    log.items.iter().position(|item| matches!(item, Item::Said(text) if text == words)).unwrap_or_else(|| panic!("{words:?} is a row of the Thread"))
}

#[test]
fn the_call_that_is_on_leaves_out_what_it_said_and_the_short_answer_to_it_and_nothing_else() {
    let mut log = log_of(vec![hello(), user("write the docs"), Event::Started, said_event("Written."), done()]);
    tell(&mut log, [user("now by voice"), Event::Started, said_event("Let me look.")]);
    tell(&mut log, a_tool_runs());
    tell(&mut log, [said_event("Fixed it."), done(), user("and typed again"), Event::Started, said_event("Typed answer."), done()]);
    log.keep_spoken_in(&[(2, THIS)]);
    let (spoken, answer) = (row_of(&log, "now by voice"), said_at(&log, "Fixed it."));
    assert_eq!(log.call_talk(Some(THIS), &[]), [spoken, answer], "the message and its answer: not what was typed, what was done, or what was said while the work went on");
    assert!(log.call_talk(None, &[]).is_empty(), "a call that is over and left no line leaves its words where they were");
    assert!(log.call_talk(Some(EARLIER), &[]).is_empty(), "the strip of one call stands for the words of that call and of no other");
    assert_eq!(log.call_of_talk(spoken), Some(THIS));
    assert_eq!(log.call_of_talk(answer), Some(THIS), "the answer is among the words of the call that was answered");
    assert_eq!(log.call_of_talk(row_of(&log, "write the docs")), None, "and a message that was written is of no call");
}

#[test]
fn the_words_of_a_call_that_ended_are_left_out_only_while_the_line_it_left_says_where_they_begin() {
    let mut log = log_of(vec![hello(), user("write the docs"), Event::Started, said_event("Written."), done()]);
    tell(&mut log, [user("now by voice"), Event::Started, said_event("Heard."), done()]);
    log.keep_spoken_in(&[(2, THIS)]);
    let (spoken, answer) = (row_of(&log, "now by voice"), said_at(&log, "Heard."));
    // The call ends: the line is put after what it said, and names the row that its words begin at.
    let at = log.items.len();
    log.put(Item::Note { text: call_note::words(Ended { secs: 9, messages: 1 }), bad: false });
    assert!(log.call_talk(None, &[]).is_empty(), "a line that cannot say where the words begin stands for none of them");
    log.remember_call_start(at, spoken);
    assert_eq!(log.call_talk(None, &[]), [spoken, answer], "the line that names the first message stands for what the call said");
    assert!(log.call_talk(None, &[THIS]).is_empty(), "and a call whose words the person asked to see has them among the rows");
    assert_eq!(log.call_talk(Some(EARLIER), &[]), [spoken, answer], "the line holds whatever strip stands over the Thread");
}

#[test]
fn a_message_that_the_agent_tells_after_the_line_of_its_call_is_not_left_out() {
    let mut log = log_of(vec![hello(), user("first by voice"), Event::Started, said_event("Heard."), done()]);
    let at = log.items.len();
    log.put(Item::Note { text: call_note::words(Ended { secs: 9, messages: 2 }), bad: false });
    tell(&mut log, [user("late by voice"), Event::Started, said_event("Heard late."), done()]);
    log.keep_spoken_in(&[(1, THIS), (2, THIS)]);
    log.remember_call_start(at, row_of(&log, "first by voice"));
    assert_eq!(log.call_talk(None, &[]), [row_of(&log, "first by voice"), said_at(&log, "Heard.")], "what stands after the line is not what the line stands for");
}

#[test]
fn an_answer_that_is_more_than_talk_stays_among_the_rows_and_the_message_it_answers_does_not() {
    let long = "word ".repeat(200);
    let cases = [
        ("Here it is:\n```rust\nfn main() {}\n```", "a block of code"),
        ("| a | b |\n|---|---|\n| 1 | 2 |", "a table"),
        ("# Findings\nAll fine.", "a heading"),
        (long.as_str(), "more than is said in a breath"),
    ];
    for (answer, why) in cases {
        let mut log = log_of(vec![hello(), user("by voice"), Event::Started, said_event(answer), done()]);
        log.keep_spoken_in(&[(1, THIS)]);
        assert_eq!(log.call_talk(Some(THIS), &[]), [row_of(&log, "by voice")], "{why} is a thing to read: the message is left out and the answer is not");
    }
    let mut short = log_of(vec![hello(), user("by voice"), Event::Started, said_event("Two sentences. Nothing more."), done()]);
    short.keep_spoken_in(&[(1, THIS)]);
    assert_eq!(short.call_talk(Some(THIS), &[]).len(), 2, "plain words of a breath are talk");
}

#[test]
fn an_answer_is_left_out_only_when_it_is_the_last_word_of_a_turn_that_ended_well() {
    // The agent went on to work after those words: they were said while it worked, and no answer stands at the end.
    let mut worked = log_of(vec![hello(), user("by voice"), Event::Started, said_event("Looking.")]);
    tell(&mut worked, a_tool_runs());
    tell(&mut worked, [done()]);
    worked.keep_spoken_in(&[(1, THIS)]);
    assert_eq!(worked.call_talk(Some(THIS), &[]), [row_of(&worked, "by voice")], "words before work are not the answer");
    // The turn is at work still, or it did not end well: nothing is said of it.
    let mut running = log_of(vec![hello(), user("by voice"), Event::Started, said_event("Working on it.")]);
    running.keep_spoken_in(&[(1, THIS)]);
    assert_eq!(running.call_talk(Some(THIS), &[]), [row_of(&running, "by voice")], "the turn has not ended");
    for how in [How::Failed, How::Stopped] {
        let mut over = log_of(vec![hello(), user("by voice"), Event::Started, said_event("Sorry."), Event::Done { how, words: "x".into(), secs: 1 }]);
        over.keep_spoken_in(&[(1, THIS)]);
        assert_eq!(over.call_talk(Some(THIS), &[]), [row_of(&over, "by voice")], "{how:?}: what was said before an end that went badly stays");
    }
    // What the agent says by itself after the end of the turn is no answer to the message.
    let mut on_its_own = log_of(vec![hello(), user("by voice"), Event::Started, said_event("Heard."), done(), Event::Started, said_event("The build finished."), done()]);
    on_its_own.keep_spoken_in(&[(1, THIS)]);
    assert_eq!(on_its_own.call_talk(Some(THIS), &[]), [row_of(&on_its_own, "by voice"), said_at(&on_its_own, "Heard.")]);
    // A message that the person wrote before the turn ended makes the whole of its words doubtful.
    let mut steered = log_of(vec![hello(), user("by voice"), Event::Started, said_event("Heard."), user("and a typed word"), said_event("Typed answer."), done()]);
    steered.keep_spoken_in(&[(1, THIS)]);
    assert_eq!(steered.call_talk(Some(THIS), &[]), [row_of(&steered, "by voice")]);
}

#[test]
fn a_message_that_waits_or_was_typed_or_said_by_another_call_or_by_none_known_is_not_left_out() {
    let mut log = log_of(vec![hello(), user("one by voice"), Event::Started, said_event("Heard one."), done()]);
    tell(&mut log, [user("two by an earlier call"), Event::Started, said_event("Heard two."), done()]);
    tell(&mut log, [user("three typed"), Event::Started, said_event("Heard three."), done()]);
    tell(&mut log, [user("four by a call that is not known"), Event::Started, said_event("Heard four."), done()]);
    tell(&mut log, [Event::User { text: "five waits".into(), queued: true, files: Vec::new() }]);
    log.keep_spoken_in(&[(1, THIS), (2, EARLIER), (5, THIS)]);
    log.keep_spoken(&[4]);
    assert_eq!(
        log.call_talk(Some(THIS), &[]),
        [row_of(&log, "one by voice"), said_at(&log, "Heard one.")],
        "only what this call said and the agent took, and the answer to it"
    );
    assert_eq!(log.call_talk(Some(EARLIER), &[]), [row_of(&log, "two by an earlier call"), said_at(&log, "Heard two.")], "and the other call's strip stands for its own");
}
