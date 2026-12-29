//! What the model thought, in a session of pi that is loaded again: the Thread has the same thoughts that the live turn told (`thinking_delta`), before the words of the answer they came with, and
//! nothing of a block that pi redacted or that has no words. The shape of a block is the one of pi's pages (`thinking`, `redacted`, `thinkingSignature`).

use super::stand_in::*;
use super::*;

const SESSION: &str = "11111111-2222-3333-4444-555555555555";

#[test]
fn a_session_that_is_loaded_again_has_the_thoughts_of_each_answer_before_its_words() {
    let mut wire = Wire::started_in(SESSION);
    wire.pi.history = vec![
        json!({"role": "user", "content": "hello"}),
        json!({"role": "assistant", "content": [
            {"type": "thinking", "thinking": "The person greets me.", "thinkingSignature": "opaque"},
            {"type": "thinking", "thinking": "", "redacted": true, "thinkingSignature": "opaque"},
            {"type": "thinking", "thinking": "hidden by pi", "redacted": true},
            {"type": "thinking", "thinking": "   "},
            {"type": "text", "text": "Hi."},
        ]}),
        json!({"role": "user", "content": "thanks"}),
    ];
    wire.asks(1, "session/load", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": []}));
    let told = updates(&wire.kept);
    let order: Vec<&str> = told.iter().map(|update| update["sessionUpdate"].as_str().unwrap_or("?")).collect();
    assert_eq!(order[..4], ["user_message_chunk", "agent_thought_chunk", "agent_message_chunk", "user_message_chunk"], "{told:?}");
    assert_eq!(told[1]["content"]["text"], "The person greets me.");
    assert_eq!(told.iter().filter(|update| update["sessionUpdate"] == "agent_thought_chunk").count(), 1, "a block that was redacted or has no words is not told: {told:?}");
}
