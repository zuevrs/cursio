//! "Send now" while the agent compacts its context (b441; T3 Code #25837, where Steer did nothing while a compaction ran). A compaction is a
//! turn of its own (`/compact`), and the engine keeps what the agent says in it out of the Thread (`Engine::compacting`: the status line
//! becomes one quiet note when the turn ends). The message that waits must be neither lost nor sent twice, whichever way the agent takes
//! it: stopped for (every ACP agent), refused (Codex says that a compaction cannot be steered), or taken into the turn (Claude Code's
//! adapter); and what the agent then says to the message is said. Stand-in agents only, never a real one.

use super::*;

/// The program of Claude Code's adapter and of Codex's, as a Thread starts them: the card of the agent is the card of its command.
fn claude_command() -> Vec<String> {
    vec!["npx".into(), "-y".into(), "@agentclientprotocol/claude-agent-acp".into()]
}

fn codex_command() -> Vec<String> {
    vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()]
}

/// A Thread whose agent is at work on `/compact` (the turn is id 3), with nothing waiting. `top_meta` is the `_meta` at the top of the
/// agent's `initialize` answer, where Claude Code's adapter says that it takes a message into a turn.
fn compacting(command: Vec<String>, top_meta: Option<Value>) -> Talk {
    let mut talk = Talk::new(Options { command, prompt: Some("/compact".into()), ..chatty() });
    talk.ev(Ev::Start);
    let mut result = json!({
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    });
    if let Some(meta) = top_meta {
        result["_meta"] = meta;
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": result}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(prompts_sent(&talk), ["/compact"]);
    talk.heard();
    talk
}

/// A message is put in the strip and Send now is pressed on it.
fn send_now(talk: &mut Talk, words: &str) {
    talk.says(chat::Input::Say { text: words.into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: words.into() });
}

/// The requests of this method that the engine sent.
fn sent_of(talk: &Talk, method: &str) -> Vec<Value> {
    talk.sent.iter().filter(|line| line["method"] == method).cloned().collect()
}

/// Everything that was said in these events, in order.
fn said_in(told: &[chat::Event]) -> String {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn notes_in(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

#[test]
fn send_now_stops_a_compaction_for_an_agent_that_cannot_be_steered_and_the_message_goes_once_as_an_ordinary_turn() {
    let mut talk = compacting(vec![], None);
    send_now(&mut talk, "second");
    assert_eq!(cancels(&talk), 1, "{:?}", talk.sent_methods());
    assert_eq!(talk.engine.waiting(), ["second"], "it waits for the end of the compaction and is not lost");
    // The press is not the end: the agent says that it stopped.
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, words, .. } if words == "Stopped to send your message")),
        "the compaction says that it was stopped, and for what: {told:?}"
    );
    assert_eq!(prompts_sent(&talk), ["/compact", "second"], "the message is sent once");
    assert!(talk.engine.waiting().is_empty());
    // The turn that goes now is no compaction: its words are not kept out of the Thread.
    talk.heard();
    talk.update(said("Here it is."));
    assert_eq!(said_in(&talk.heard()), "Here it is.");
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["/compact", "second"], "and still once");
}

#[test]
fn a_compaction_that_codex_does_not_let_steer_gives_the_message_back_with_the_reason_and_it_goes_once_when_the_compaction_ends() {
    let mut talk = compacting(codex_command(), None);
    send_now(&mut talk, "second");
    let steers = sent_of(&talk, "turn/steer");
    assert_eq!(steers.len(), 1, "{:?}", talk.sent_methods());
    assert_eq!(cancels(&talk), 0, "the compaction is not stopped for a message that is steered");
    talk.heard();
    // Codex's compaction is a turn that takes no message into it.
    talk.hears(json!({"jsonrpc": "2.0", "id": steers[0]["id"], "error": {"code": -32600, "message": "cannot steer a compact turn"}}));
    let told = talk.heard();
    let notes = notes_in(&told);
    assert!(
        notes.iter().any(|(text, bad)| *bad && text.contains("did not take it while it works") && text.contains("cannot steer a compact turn") && text.starts_with("Your message is back in the queue.")),
        "the press says what became of it: {notes:?}"
    );
    // Mended to the NEW fact: a steer that was not taken is told by its own event, and a `User` that waits is a message of its own, which this message is not.
    assert!(told.iter().any(|event| matches!(event, chat::Event::SteerGivenBack { text, .. } if text == "second")), "its row is in the strip again: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::User { queued: true, .. })), "and it is not told as a new message that waits: {told:?}");
    assert_eq!(talk.engine.waiting(), ["second"]);
    assert_eq!(prompts_sent(&talk), ["/compact"], "it is not sent while the compaction runs");
    // The compaction ends by itself and the message is what comes next: once.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["/compact", "second"]);
    assert_eq!(sent_of(&talk, "turn/steer").len(), 1, "the agent was asked to steer once");
    assert!(talk.engine.waiting().is_empty());
}

#[test]
fn a_message_that_is_taken_into_a_compaction_is_answered_in_the_thread_and_none_of_its_words_is_kept_out_of_it() {
    let steers = Some(json!({"steering": {"supported": true}}));
    let mut talk = compacting(claude_command(), steers);
    send_now(&mut talk, "also check Cargo.toml");
    let sent = sent_of(&talk, "_session/steering");
    assert_eq!(sent.len(), 1, "{:?}", talk.sent_methods());
    assert_eq!(cancels(&talk), 0, "the compaction is not stopped for a message that the agent takes in");
    talk.hears(json!({"jsonrpc": "2.0", "id": sent[0]["id"], "result": {"outcome": "injected"}}));
    talk.heard();
    // The adapter keeps the turn's one `session/prompt` open: the compaction ends, and the message is answered in the turn that goes on.
    let message = |id: &str, words: &str| json!({"sessionUpdate": "agent_message_chunk", "messageId": id, "content": {"type": "text", "text": words}});
    talk.update(message("m1", "Context compacted."));
    talk.update(message("m2", "Looking at Cargo.toml."));
    talk.update(call("t1", "Read Cargo.toml", "read", "completed"));
    talk.update(message("m3", "It is fine."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    let said = said_in(&told);
    assert!(said.contains("Looking at Cargo.toml."), "the words that answer the message are said, before the tool as after it: {said:?}");
    assert!(said.contains("It is fine."), "{said:?}");
    assert_eq!(prompts_sent(&talk), ["/compact"], "a message that was taken in is not sent again as a turn of its own");
    assert!(talk.engine.waiting().is_empty());
}

#[test]
fn a_status_of_the_compaction_that_came_before_the_message_was_taken_in_is_still_the_one_quiet_note() {
    let steers = Some(json!({"steering": {"supported": true}}));
    let mut talk = compacting(claude_command(), steers);
    talk.update(said("Context compacted."));
    assert!(talk.heard().iter().all(|event| !matches!(event, chat::Event::Said { .. })), "a compaction's status is no bubble");
    send_now(&mut talk, "also check Cargo.toml");
    let sent = sent_of(&talk, "_session/steering");
    talk.hears(json!({"jsonrpc": "2.0", "id": sent[0]["id"], "result": {"outcome": "injected"}}));
    let told = talk.heard();
    assert_eq!(notes_in(&told), [("Context compacted.".to_string(), false)], "{told:?}");
    assert_eq!(said_in(&told), "", "{told:?}");
    // What comes after is the answer to the message, and is said as it comes.
    talk.update(said("Cargo.toml is fine."));
    assert_eq!(said_in(&talk.heard()), "Cargo.toml is fine.");
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert!(notes_in(&told).is_empty(), "the status was told once: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
}

#[test]
fn a_steer_that_codex_does_take_into_a_compaction_lets_the_words_after_it_be_said() {
    let mut talk = compacting(codex_command(), None);
    send_now(&mut talk, "second");
    let steers = sent_of(&talk, "turn/steer");
    talk.hears(json!({"jsonrpc": "2.0", "id": steers[0]["id"], "result": {"turnId": "turn-7"}}));
    talk.heard();
    talk.update(said("Here is the answer."));
    assert_eq!(said_in(&talk.heard()), "Here is the answer.");
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["/compact"], "a message that was taken in is not sent again");
}
