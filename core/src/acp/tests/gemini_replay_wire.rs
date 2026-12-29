//! The wire of Gemini CLI 0.68.0 telling a saved session again that had a command in it, as it was recorded when a real one was loaded: a typed message and its
//! answer, a typed message that asked for a command, the placeholder the program writes for the answer of that command (it was stopped), and a last typed message with
//! its answer. No chunk has a `messageId`. The reader of such a replay was first written from the words of the report of that load (`replay_context`, whose chunks are
//! typed); this file reads the chunks themselves, in their order and their words, through the engine as a window does when it goes back to a session. The folder
//! of that session was empty, so its context is the short one. No real agent.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

const SESSION: &str = "5b3b7644-1534-46e4-8a82-997d1e907e1f";

/// The chunks of the load, in the recorded order: `(who, words)`, none with an id.
fn recorded() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "user",
            "<session_context>\nThis is the Gemini CLI. We are setting up the context for our chat.\nToday's date is Sunday, November 22, 2026 (formatted according to the user's locale).\n\
             My operating system is: darwin\nThe project's temporary directory is: ~/.gemini/tmp/work\n- **Workspace Directories:**\n  - /private/tmp/rows/work\n\
             - **Directory Structure:**\n\nShowing up to 200 items (files + folders).\n\n/private/tmp/rows/work/\n\n\n\n</session_context>",
        ),
        ("user", "Reply with the single word ONE and nothing else."),
        ("agent", "ONE"),
        ("user", "Run this and tell me when it is done: for i in 1 2 3 4 5 6 7 8 9 10; do echo line $i; sleep 3; done"),
        ("user", "[Function Response: run_shell_command]"),
        ("user", "Reply with the single word TWO and nothing else."),
        ("agent", "TWO"),
    ]
}

/// What a window reads when the program tells these chunks as the answer to `session/load`.
fn loaded(chunks: &[(&str, &str)]) -> chat::ChatLog {
    let mut talk = Talk::new(Options { resume: Some(SESSION.into()), ..thread_of(VendorId::Gemini) });
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent.last().expect("a request")["method"], "session/load", "{:?}", talk.sent_methods());
    for (who, words) in chunks {
        let update = if *who == "user" {
            json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": words}})
        } else {
            said(words)
        };
        in_session(&mut talk, SESSION, update);
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    log
}

/// The words of the messages of the person in the Thread, in order.
fn the_person_said(log: &chat::ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_recorded_replay_of_a_turn_with_a_stopped_command_comes_back_as_the_three_messages_that_were_typed() {
    let log = loaded(&recorded());
    assert_eq!(
        the_person_said(&log),
        [
            "Reply with the single word ONE and nothing else.",
            "Run this and tell me when it is done: for i in 1 2 3 4 5 6 7 8 9 10; do echo line $i; sleep 3; done",
            "Reply with the single word TWO and nothing else."
        ],
        "three typed, three back, none with words that nobody typed: {:?}",
        log.describe()
    );
    let shown = log.describe().join("\n");
    assert!(!shown.contains("Function Response"), "the placeholder of the answer of the command is nowhere in the Thread: {shown}");
    assert!(!shown.contains("session_context"), "nor is the context that the program writes at the head of its sessions: {shown}");
    let answers: Vec<&chat::Item> = log.items.iter().filter(|item| matches!(item, chat::Item::Said(_))).collect();
    assert_eq!(answers.len(), 2, "the two answers are where they were: {:?}", log.describe());
}

#[test]
fn the_same_chunks_with_the_placeholder_left_out_come_back_the_same() {
    // Whether the placeholder is there or not is no difference to what the person typed: the replay has nothing of its own in the Thread.
    let without: Vec<(&str, &str)> = recorded().into_iter().filter(|(_, words)| !words.starts_with("[Function Response")).collect();
    assert_eq!(without.len(), recorded().len() - 1);
    assert_eq!(the_person_said(&loaded(&without)), the_person_said(&loaded(&recorded())));
}
