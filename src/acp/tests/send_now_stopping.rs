//! `Send now` that STOPS the turn (`Input::SendNowStopping`, what the choice `interrupt` of `queue_send_now` says). The plain `Send now` gives an agent that takes a
//! message into the turn the message that way and asks nothing to stop (`steer_claude.rs`, `turns.rs`); this one never does: the turn is asked to stop for every agent, and the message
//! goes first, as a turn of its own, when it has ended. For an agent that cannot be steered the two are the same, which is what the last test says. No real agent runs.

use super::steer_claude::{at_work as claude_at_work, cancels, says_it_steers, steers};
use super::*;

/// A Codex Thread that has a turn at work (`first`), with the message `queued` waiting behind it.
fn codex_at_work() -> Talk {
    let command = ["npx", "-y", "@agentclientprotocol/codex-acp"].map(String::from).to_vec();
    let mut talk = Talk::new(Options { command, prompt: Some("first".into()), ..chatty() });
    talk.up();
    talk.says(chat::Input::Say { text: "queued".into(), files: vec![] });
    talk.heard();
    talk
}

/// How many `turn/steer` requests (Codex's own way to take a message into the turn) the engine sent.
fn turn_steers(talk: &Talk) -> usize {
    talk.sent.iter().filter(|line| line["method"] == "turn/steer").count()
}

#[test]
fn send_now_that_stops_asks_codex_to_stop_the_turn_and_never_puts_the_message_into_it() {
    let mut talk = codex_at_work();
    talk.says(chat::Input::SendNowStopping { at: 0, text: "queued".into() });
    assert_eq!(turn_steers(&talk), 0, "no request takes it into the turn: {:?}", talk.sent_methods());
    assert_eq!(cancels(&talk), 1, "the turn is asked to stop: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.waiting(), ["queued"], "the message stands first in line for the end of the turn");
    // The turn ends as stopped and the message goes, as a turn of its own.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert_eq!(prompts_sent(&talk), ["first", "queued"]);
}

#[test]
fn the_plain_send_now_still_puts_the_message_into_the_turn_of_the_same_agent() {
    let mut talk = codex_at_work();
    talk.says(chat::Input::SendNow { at: 0, text: "queued".into() });
    assert_eq!(turn_steers(&talk), 1, "{:?}", talk.sent_methods());
    assert_eq!(cancels(&talk), 0, "the turn goes on: {:?}", talk.sent_methods());
}

#[test]
fn send_now_that_stops_stops_an_agent_that_said_it_takes_a_message_in_as_well() {
    // Claude Code's adapter said in `initialize` that it has the steering request.
    let mut talk = claude_at_work(says_it_steers());
    talk.says(chat::Input::Say { text: "later".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "urgent".into(), files: vec![] });
    talk.heard();
    talk.says(chat::Input::SendNowStopping { at: 1, text: "urgent".into() });
    assert!(steers(&talk).is_empty(), "no steering request: {:?}", talk.sent_methods());
    assert_eq!(cancels(&talk), 1, "{:?}", talk.sent_methods());
    assert_eq!(talk.engine.waiting(), ["urgent", "later"], "it goes first and the other keeps its place behind it");
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert_eq!(prompts_sent(&talk), ["first", "urgent"], "the message that was pressed is the next turn, and the other waits");
}

#[test]
fn for_an_agent_that_cannot_be_steered_both_words_do_the_same() {
    let said = |input: chat::Input| {
        let mut talk = Talk::new(Options { command: vec!["cursor-agent".into(), "acp".into()], prompt: Some("first".into()), ..chatty() });
        talk.up();
        talk.says(chat::Input::Say { text: "queued".into(), files: vec![] });
        talk.heard();
        talk.says(input);
        (cancels(&talk), steers(&talk).len(), talk.engine.waiting())
    };
    let plain = said(chat::Input::SendNow { at: 0, text: "queued".into() });
    let stopping = said(chat::Input::SendNowStopping { at: 0, text: "queued".into() });
    assert_eq!(plain, stopping, "an agent with no way into the turn is stopped by both");
    assert_eq!(plain.0, 1);
}
