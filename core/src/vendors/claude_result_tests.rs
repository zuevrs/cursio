//! What Claude Code's card makes of the message of a call that failed (`result_without_marks`). The frame is the real one (the adapter with an `Edit` whose text was not in the file, 2026-12-11,
//! `acp::tests::captures::claude-2026-12-11-edit-d6e9`): the message stands in a fence with the tags that the model reads it by round it. The row says the message and not the tags, and nothing else of
//! any update is changed.

use super::VendorId;
use serde_json::{Value, json};

fn made(id: VendorId, update: &Value) -> Option<Value> {
    id.spec().acp_quirks.result_without_marks(update)
}

/// The words of the real failed call, as the wire has them.
const REAL: &str = "```\n<tool_use_error>String to replace not found in file.\nString: zzz not here</tool_use_error>\n```";

fn failed(words: &str) -> Value {
    json!({
        "toolCallId": "T2",
        "sessionUpdate": "tool_call_update",
        "status": "failed",
        "content": [{"type": "content", "content": {"type": "text", "text": words}}],
    })
}

/// The words of the first block of what the card made of `update`.
fn said_by(update: &Value) -> Option<String> {
    made(VendorId::Claude, update).map(|made| made["content"][0]["content"]["text"].as_str().expect("a text").to_string())
}

#[test]
fn the_real_message_of_a_failed_edit_is_said_without_the_tags_and_keeps_its_fence() {
    assert_eq!(said_by(&failed(REAL)).as_deref(), Some("```\nString to replace not found in file.\nString: zzz not here\n```"));
}

#[test]
fn nothing_but_the_tags_is_taken_out_of_the_update() {
    let update = failed(REAL);
    let made = made(VendorId::Claude, &update).expect("the tags were there");
    let mut same = made.clone();
    same["content"] = update["content"].clone();
    assert_eq!(same, update, "every field but the words is as the agent said it");
}

#[test]
fn a_message_without_the_tags_a_call_that_did_not_fail_and_an_update_without_words_are_left_alone() {
    assert!(made(VendorId::Claude, &failed("```\nFile does not exist.\n```")).is_none());
    // A call that was made may print the tags: they are the words of a file that was read, not marks of the agent's.
    let mut read = failed(REAL);
    read["status"] = json!("completed");
    assert!(made(VendorId::Claude, &read).is_none());
    assert!(made(VendorId::Claude, &json!({"sessionUpdate": "tool_call_update", "toolCallId": "T2", "status": "failed"})).is_none());
    assert!(made(VendorId::Claude, &json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": REAL}})).is_none());
}

#[test]
fn a_tag_in_a_block_of_text_without_a_nested_content_is_taken_out_and_a_block_that_is_no_text_is_left() {
    let update = json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "T2", "status": "failed",
        "content": [
            {"type": "diff", "path": "a.txt", "oldText": "<tool_use_error>x</tool_use_error>", "newText": "y"},
            {"text": "<tool_use_error>no such tool</tool_use_error>"},
        ],
    });
    let made = made(VendorId::Claude, &update).expect("a tag is there");
    assert_eq!(made["content"][0], update["content"][0], "a diff is no words of an error");
    assert_eq!(made["content"][1]["text"], "no such tool");
}

#[test]
fn the_cards_of_other_agents_leave_the_same_words_as_they_were() {
    for id in [VendorId::Codex, VendorId::Cursor, VendorId::Gemini] {
        assert!(made(id, &failed(REAL)).is_none(), "{id:?}");
    }
}
