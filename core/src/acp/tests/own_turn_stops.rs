//! How a turn that the agent began itself is shown when the program's notice says how it ended (`turn_completed` of `_x.ai/session_notification`): as the answer to a prompt is shown, a reason that the Thread has no
//! name for is a stop that says it, and not an end that went well. The notice has the shape of the real wire (Grok Build 1.0.89, `vendors/traces/grok/grok_loop_fire.jsonl`); `hook_blocked` and `hook_stopped` are
//! the program's own reasons for a turn that a hook ended, read in the strings of the installed program 1.0.106 and not seen on a wire. No agent runs.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

/// A Grok Thread that is up in its session, with a turn of the agent's own begun by a thought that no prompt of ours opened.
fn at_work() -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Grok));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentCapabilities": {"promptCapabilities": {"image": true, "embeddedContext": true}, "loadSession": true},
        "agentInfo": {"name": "grok", "version": "1.0.106"},
        "authMethods": [],
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk.update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "The loop fired."}}));
    assert!(talk.engine.in_own_turn(), "the thought opened a turn of the agent's own");
    talk.heard();
    talk
}

/// The notice that ends a turn, on the Thread's session, with the reason that the program gave.
fn turn_completed(reason: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "_x.ai/session_notification", "params": {"sessionId": "s1", "update": {
        "sessionUpdate": "turn_completed", "prompt_id": "subagent-completed-01a24b87-f5fe-7042-af2f-1b400c981bba", "stop_reason": reason,
        "usage": {"inputTokens": 13586, "outputTokens": 113, "totalTokens": 13699},
    }}})
}

/// How the turn of the agent's own ended, and the words that went with it, once the program said `reason`.
fn ended_by(reason: Value) -> Vec<(chat::How, String)> {
    let mut talk = at_work();
    talk.hears(turn_completed(reason));
    let told = talk.heard();
    assert!(!talk.engine.in_own_turn(), "the notice ended the turn at once: {told:?}");
    dones(&told)
}

#[test]
fn a_turn_that_a_hook_stopped_is_shown_as_stopped_as_the_answer_to_a_prompt_would_be_and_a_turn_that_ended_is_done() {
    for (reason, how) in [
        ("end_turn", chat::How::Fine),
        ("cancelled", chat::How::Stopped),
        ("refusal", chat::How::Failed),
        ("max_tokens", chat::How::Stopped),
        ("max_turn_requests", chat::How::Stopped),
        ("hook_stopped", chat::How::Stopped),
        ("hook_blocked", chat::How::Stopped),
    ] {
        let done = ended_by(json!(reason));
        assert_eq!(done.iter().map(|(how, _)| *how).collect::<Vec<_>>(), [how], "{reason}: {done:?}");
    }
}

#[test]
fn the_word_that_the_program_gave_for_a_stop_is_the_one_that_is_shown_cut_where_it_is_long() {
    let done = ended_by(json!("hook_stopped"));
    assert!(done[0].1.contains("hook_stopped"), "{done:?}");
    let done = ended_by(json!("x".repeat(400)));
    assert_eq!(done.len(), 1, "{done:?}");
    assert!(done[0].1.chars().count() < 100, "a long word is cut: {done:?}");
}

#[test]
fn a_notice_with_no_reason_is_the_plain_end_of_a_turn() {
    for reason in [json!(null), json!(" "), json!(7)] {
        let done = ended_by(reason.clone());
        assert_eq!(done.iter().map(|(how, _)| *how).collect::<Vec<_>>(), [chat::How::Fine], "{reason}: {done:?}");
    }
}
