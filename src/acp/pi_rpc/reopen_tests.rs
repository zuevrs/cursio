//! A session of pi that is loaded again draws what its turn drew: the same thoughts, words and rows of calls, in the same order. The turn is pi's records as a run says them (words in pieces, a call and its
//! end) and the session is the messages that pi keeps of that run (`get_messages`); the two are compared by what the Thread draws, with the pieces of one kind joined and without the words of the person, which
//! a turn of the Thread does not hear back from pi.

use super::stand_in::*;
use super::*;

const SESSION: &str = "11111111-2222-3333-4444-555555555555";

/// What the Thread draws of these updates: the thoughts and the words with their pieces joined, and each call and its end by the id of its row and what it printed.
fn drawn(updates: &[Value]) -> Vec<String> {
    let mut drawn: Vec<String> = Vec::new();
    for update in updates {
        let kind = update["sessionUpdate"].as_str().unwrap_or_default();
        match kind {
            "agent_thought_chunk" | "agent_message_chunk" => {
                let (head, text) = (format!("{kind}: "), update["content"]["text"].as_str().unwrap_or_default());
                match drawn.last_mut() {
                    Some(last) if last.starts_with(&head) => last.push_str(text),
                    _ => drawn.push(format!("{head}{text}")),
                }
            }
            "tool_call" => drawn.push(format!("tool_call {} {} {}", update["toolCallId"], update["title"], update["rawInput"])),
            "tool_call_update" => drawn.push(format!("tool_call_update {} {} {}", update["toolCallId"], update["status"], update["content"])),
            _ => {}
        }
    }
    drawn
}

#[test]
fn a_session_that_is_loaded_again_draws_what_its_turn_drew_and_in_the_same_order() {
    // The turn: what the model thought and said in pieces, a call that went well and one that failed, and the words after them.
    let mut turn = Wire::open();
    turn.play(&[
        thinking_delta("I will "),
        thinking_delta("look."),
        text_delta("I will run "),
        text_delta("ls."),
        tool_start("call-1", "bash", json!({"command": "ls"})),
        tool_end("call-1", "bash", "a.txt\nb.txt", false),
        tool_start("call-2", "read", json!({"path": "c.txt"})),
        tool_end("call-2", "read", "no such file", true),
        text_delta("Two "),
        text_delta("files."),
    ]);
    let live = drawn(&turn.updates());
    assert_eq!(live.len(), 7, "a thought, words, two calls with their ends, and words: {live:?}");

    // The session, as pi keeps what it said: one message of the model with its thoughts, words and calls, the result of each call, and the message that comes after them.
    let mut wire = Wire::started_in(SESSION);
    wire.pi.history = vec![
        json!({"role": "user", "content": "list the files"}),
        json!({"role": "assistant", "content": [
            {"type": "thinking", "thinking": "I will look."},
            {"type": "text", "text": "I will run ls."},
            {"type": "toolCall", "id": "call-1", "name": "bash", "arguments": {"command": "ls"}},
            {"type": "toolCall", "id": "call-2", "name": "read", "arguments": {"path": "c.txt"}},
        ]}),
        json!({"role": "toolResult", "toolCallId": "call-1", "toolName": "bash", "isError": false, "content": [{"type": "text", "text": "a.txt\nb.txt"}]}),
        json!({"role": "toolResult", "toolCallId": "call-2", "toolName": "read", "isError": true, "content": [{"type": "text", "text": "no such file"}]}),
        json!({"role": "assistant", "content": [{"type": "text", "text": "Two files."}]}),
    ];
    wire.asks(1, "session/load", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": []}));
    let again = drawn(&updates(&wire.kept));
    assert_eq!(again, live, "the Thread that is opened again is the Thread that the turn made");
}
