//! A line of the person's that begins with a command of the agent's and that the agent answers with nothing. Grok answers `/context` in 17 ms with `end_turn` and no frame at all (SEEN in a live run of
//! 2026-12-06), and `/compact` of a session with nothing in it in 12 s the same way: the Thread had the person's line and the end of the turn and said nothing of the line, so a person who pressed Enter saw
//! nothing happen. The turn ends as it always did, and ONE quiet note says `NAME answered nothing to /context`, with the name that the card gives the agent and the first word of the line as it was typed. A line
//! that is no command ends empty as it did; a compaction says its own end; a turn that the person stopped or that failed says what it says.
//!
//! The agent here is a stand-in that ends the turn with the stop reason and no frame; no Grok runs.

use super::dialect_helpers::{ends_turn, say, thread_of};
use super::grok_dialect::{hello, session};
use super::*;
use crate::vendors::VendorId;

/// A Thread of Grok that is up and idle.
fn up_grok() -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Grok));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session()}));
    talk.heard();
    talk
}

/// The quiet notes that a window was told of, in the order told.
fn notes_in(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: false } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// What the note says of `command` in a Thread of Grok: the name that the card gives the agent, which is `Grok Build` since it is one program with Cursor Agent (mended to the new fact: it was `Grok`).
fn said_to(command: &str) -> String {
    format!("{} answered nothing to /{command}", VendorId::Grok.spec().display_name)
}

/// The notes of the kind this file is about.
fn nothing_notes(told: &[chat::Event]) -> Vec<String> {
    notes_in(told).into_iter().filter(|note| note.contains("answered nothing")).collect()
}

/// Where the end of the turn is among the events that a window was told of.
fn end_at(told: &[chat::Event]) -> usize {
    told.iter().position(|event| matches!(event, chat::Event::Done { .. })).expect("the turn ended")
}

#[test]
fn a_command_that_the_agent_ends_with_no_frame_is_one_quiet_note_before_the_end_of_the_turn() {
    let mut talk = up_grok();
    say(&mut talk, "/context");
    talk.heard();
    ends_turn(&mut talk, "end_turn");
    let told = talk.heard();
    assert_eq!(nothing_notes(&told), [said_to("context")], "{told:?}");
    // It stands under the person's line, before the end of the turn, and the end is told as it always was.
    let note_at = told.iter().position(|event| matches!(event, chat::Event::Note { text, .. } if text.contains("answered nothing"))).unwrap();
    assert!(note_at < end_at(&told), "{told:?}");
    assert!(matches!(&told[end_at(&told)], chat::Event::Done { how: chat::How::Fine, .. }), "{told:?}");
}

#[test]
fn the_name_is_the_first_word_as_it_was_typed_and_the_rest_of_the_line_is_not_in_it() {
    let mut talk = up_grok();
    say(&mut talk, "  /Context  with some words after it ");
    talk.heard();
    ends_turn(&mut talk, "end_turn");
    assert_eq!(nothing_notes(&talk.heard()), [said_to("Context")]);
}

#[test]
fn a_sentence_that_ends_with_no_frame_is_not_touched() {
    let mut talk = up_grok();
    say(&mut talk, "say nothing at all");
    talk.heard();
    ends_turn(&mut talk, "end_turn");
    let told = talk.heard();
    assert!(nothing_notes(&told).is_empty(), "{told:?}");
    assert!(matches!(&told[end_at(&told)], chat::Event::Done { how: chat::How::Fine, .. }));
}

#[test]
fn the_note_is_made_once_for_the_command_and_not_for_the_sentence_after_it() {
    let mut talk = up_grok();
    say(&mut talk, "/context");
    ends_turn(&mut talk, "end_turn");
    let first = talk.heard();
    say(&mut talk, "and now a sentence");
    ends_turn(&mut talk, "end_turn");
    let second = talk.heard();
    say(&mut talk, "/context");
    ends_turn(&mut talk, "end_turn");
    let third = talk.heard();
    assert_eq!((nothing_notes(&first).len(), nothing_notes(&second).len(), nothing_notes(&third).len()), (1, 0, 1), "{first:?} {second:?} {third:?}");
}

#[test]
fn a_command_that_the_agent_answers_with_a_word_a_thought_or_a_call_is_not_answered_with_nothing() {
    for frame in [
        said("Context: 12% of 200k"),
        json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "Counting"}}),
        json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "Read stats", "kind": "read", "status": "pending"}),
    ] {
        let mut talk = up_grok();
        say(&mut talk, "/context");
        talk.update(frame.clone());
        ends_turn(&mut talk, "end_turn");
        let told = talk.heard();
        assert!(nothing_notes(&told).is_empty(), "{frame}: {told:?}");
    }
}

#[test]
fn a_frame_that_only_says_how_things_are_is_no_answer() {
    // The list of commands and a count of tokens say how things are, and the line was answered with nothing all the same.
    let mut talk = up_grok();
    say(&mut talk, "/context");
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "context", "description": "Show the context."}]}));
    talk.update(json!({"sessionUpdate": "usage_update", "used": 1200, "size": 200_000}));
    ends_turn(&mut talk, "end_turn");
    let told = talk.heard();
    assert_eq!(nothing_notes(&told), [said_to("context")], "{told:?}");
}

#[test]
fn a_compaction_says_its_own_end_and_is_given_no_such_note() {
    let mut talk = up_grok();
    say(&mut talk, "/compact");
    talk.heard();
    ends_turn(&mut talk, "end_turn");
    let told = talk.heard();
    assert!(nothing_notes(&told).is_empty(), "{told:?}");
    // The same with words after it: it is still the person's asking for a compaction.
    say(&mut talk, "/compact focus on the parser");
    ends_turn(&mut talk, "end_turn");
    assert!(nothing_notes(&talk.heard()).is_empty());
}

#[test]
fn a_path_is_no_command_and_a_command_that_was_stopped_or_failed_says_what_it_says() {
    let mut talk = up_grok();
    say(&mut talk, "/etc/hosts has a wrong entry");
    ends_turn(&mut talk, "end_turn");
    assert!(nothing_notes(&talk.heard()).is_empty(), "a path is not a command");
    // A Stop that ended the turn: the end is the stop's own.
    say(&mut talk, "/context");
    talk.heard();
    talk.says(chat::Input::Cancel);
    ends_turn(&mut talk, "cancelled");
    assert!(nothing_notes(&talk.heard()).is_empty(), "a stopped turn says that it was stopped");
    // A failure of the turn.
    say(&mut talk, "/context");
    talk.heard();
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "internal error"}}));
    assert!(nothing_notes(&talk.heard()).is_empty(), "a failed turn says that it failed");
}

#[test]
fn another_agent_that_ends_a_command_with_no_frame_is_named_by_its_own_card() {
    let mut talk = Talk::new(thread_of(VendorId::Droid));
    up_with(&mut talk, json!({}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    say(&mut talk, "/status");
    talk.heard();
    ends_turn(&mut talk, "end_turn");
    assert_eq!(nothing_notes(&talk.heard()), ["Droid answered nothing to /status"]);
}
