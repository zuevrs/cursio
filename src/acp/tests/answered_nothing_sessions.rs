//! What the agent says of a session that is not the Thread's is left out of the Thread (`Engine::updated`), so it is no answer to the person's line: a command that the agent answers with nothing in the
//! session of the Thread is answered with nothing, whatever it says of another one, and the Thread says so as it says it where nothing was said at all (`answered_nothing.rs`). What the agent says in the Thread's
//! own session, in one that names no session, or in the session of a helper that the Thread holds is an answer, as it was. The agent here is a stand-in that says what the test tells it to; no Grok runs.

use super::dialect_helpers::{ends_turn, say, thread_of};
use super::grok_dialect::{hello, session};
use super::*;
use crate::vendors::VendorId;

/// A Thread of Grok that is up and idle, in the session `s1`.
fn up_grok() -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Grok));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session()}));
    talk.heard();
    talk
}

/// The agent says `update`, naming the session `of` (or none).
fn says_of(talk: &mut Talk, of: Option<&str>, update: Value) {
    let params = match of {
        Some(session) => json!({"sessionId": session, "update": update}),
        None => json!({"update": update}),
    };
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": params}));
}

/// The notes that say that the agent answered nothing, in the order told.
fn nothing_notes(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: false } if text.contains("answered nothing") => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// What the Thread says of a line `/context` that the agent answered with `update` of the session `of`, and then ended the turn.
fn told_after(of: Option<&str>, update: Value) -> Vec<chat::Event> {
    let mut talk = up_grok();
    say(&mut talk, "/context");
    talk.heard();
    says_of(&mut talk, of, update);
    ends_turn(&mut talk, "end_turn");
    talk.heard()
}

fn nothing_said() -> String {
    format!("{} answered nothing to /context", VendorId::Grok.spec().display_name)
}

#[test]
fn words_of_another_session_are_no_answer_to_a_command() {
    for update in [
        said("Context: 12% of 200k"),
        json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "Counting"}}),
        json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "Read stats", "kind": "read", "status": "pending"}),
    ] {
        let told = told_after(Some("zzAnotherThread"), update.clone());
        assert_eq!(nothing_notes(&told), [nothing_said()], "{update}: {told:?}");
        // And nothing of what it said is in the Thread: that is what makes the line unanswered.
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Said { .. } | chat::Event::ToolBegan { .. })), "{update}: {told:?}");
    }
}

#[test]
fn the_same_words_in_the_session_of_the_thread_or_in_none_are_an_answer() {
    for of in [Some("s1"), None] {
        let told = told_after(of, said("Context: 12% of 200k"));
        assert!(nothing_notes(&told).is_empty(), "{of:?}: {told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Said { .. })), "{of:?}: the words are in the Thread: {told:?}");
    }
}

#[test]
fn what_a_helper_of_the_thread_says_is_at_work_and_no_answer_of_nothing() {
    let told = told_after(Some("s1:subagent:019a1b2c"), said("Looking at the files"));
    assert!(nothing_notes(&told).is_empty(), "{told:?}");
}

#[test]
fn a_line_that_the_agent_answers_in_its_own_session_after_words_of_another_is_answered() {
    let mut talk = up_grok();
    say(&mut talk, "/context");
    talk.heard();
    says_of(&mut talk, Some("zzAnotherThread"), said("Not here"));
    talk.update(said("Context: 12% of 200k"));
    ends_turn(&mut talk, "end_turn");
    let told = talk.heard();
    assert!(nothing_notes(&told).is_empty(), "{told:?}");
}
