//! What Cursor Agent's card makes of the words of a call and of its end where the program is the unified one, which is Grok's program: a call of a tool of a server through `use_tool`, a read titled with the
//! file in code marks, the number and the arrow before the first line of what a read gave back, and the end of a call whose words stand in `rawOutput`. They are read as Grok's card reads them
//! (`reword_tests`, `grok_read_tests`, `grok_result_tests`). The frames are the ones that Grok Build 1.0.89 sent (`traces/grok/grok_tools.jsonl`, `grok_read.jsonl`); Cursor Agent's own run of them was not
//! recorded, so Cursor's older program, and a program whose kind is not known yet, are held to read them as they were.

use super::cursor::kind::{ProgramKind, forced};
use super::{CallWords, Reworded, VendorId};
use serde_json::{Value, json};

/// The end of the real call of Cursio's `pane_list` that Grok Build 1.0.89 sent: no `content`, and the words under `OkayOutput` of `rawOutput`.
fn end_of_a_call_of_a_server() -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "call_e0766d7c249b46ecab8edd4d",
        "status": "completed",
        "rawOutput": {"type": "MCP", "tool_name": "pane_list", "server_name": "cursio", "output": {"OkayOutput": "[]"}},
    })
}

/// The first words of the real call that went through `use_tool`: the title is the tool's, and the name of the server and the tool, and what it was given, are in the input.
fn use_tool_input() -> Value {
    json!({"tool_input": {}, "tool_name": "cursio__pane_list"})
}

const READ_ANSWER: &str = "1\u{2192}alpha line\nbeta line\ngamma line\n";

#[test]
fn where_the_program_is_the_unified_one_the_end_of_a_call_of_a_tool_of_a_server_says_its_words_as_grok_does() {
    let _is = forced(ProgramKind::Unified);
    let update = end_of_a_call_of_a_server();
    let said = VendorId::Cursor.spec().acp_quirks.result_without_marks(&update).expect("the words that stand in rawOutput");
    assert_eq!(said["content"], json!([{"type": "content", "content": {"type": "text", "text": "[]"}}]));
    assert_eq!(Some(said), VendorId::Grok.spec().acp_quirks.result_without_marks(&update), "the same end of the same call, said alike");
}

#[test]
fn a_helpers_answer_still_goes_without_the_blocks_that_the_program_writes_after_it_for_its_model() {
    let _is = forced(ProgramKind::Unified);
    let frame = json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "h1",
        "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "Three files.\n<subagent_meta>\nid=7\n</subagent_meta>"}}],
    });
    let cleaned = VendorId::Cursor.spec().acp_quirks.result_without_marks(&frame).expect("the block goes");
    assert_eq!(cleaned["content"][0]["content"]["text"], "Three files.");
    // The end of a call of a server is no helper's answer, and the two readings do not meet in one frame.
    assert_eq!(VendorId::Cursor.spec().acp_quirks.result_without_marks(&json!({"sessionUpdate": "tool_call_update", "status": "completed"})), None);
}

#[test]
fn a_call_through_use_tool_and_a_read_with_marks_are_worded_as_grok_words_them_where_the_program_is_the_unified_one() {
    let _is = forced(ProgramKind::Unified);
    let card = VendorId::Cursor.spec().acp_quirks;
    let input = use_tool_input();
    let call = CallWords { title: "use_tool", kind: "other", meta: None, input: Some(&input), places: None };
    assert_eq!(card.reword_call(&call), Some(Reworded::titled("mcp__cursio__pane_list").with_given(json!({}))));
    assert_eq!(card.reword_call(&call), VendorId::Grok.spec().acp_quirks.reword_call(&call));
    let places = json!({"locations": [{"path": "notes.txt"}]});
    let read = CallWords { title: "Read `notes.txt`", kind: "read", meta: None, input: None, places: Some(&places) };
    assert_eq!(card.reword_call(&read), Some(Reworded::titled("Read notes.txt")));
    // A call of any other shape keeps the words that the agent gave it.
    let given = json!({"command": "cargo test"});
    let own = CallWords { title: "Run the tests", kind: "execute", meta: None, input: Some(&given), places: None };
    assert_eq!(card.reword_call(&own), None);
}

#[test]
fn the_number_before_the_first_line_of_a_read_is_left_out_of_its_row_where_the_program_is_the_unified_one() {
    let _is = forced(ProgramKind::Unified);
    let card = VendorId::Cursor.spec().acp_quirks;
    assert_eq!(card.read_result_without_numbers(READ_ANSWER).as_deref(), Some("alpha line\nbeta line\ngamma line\n"));
    assert_eq!(card.read_result_without_numbers("alpha line\nbeta line\n"), None, "a text that does not begin with a number and an arrow is the file's own");
}

#[test]
fn cursors_older_program_and_one_that_is_not_known_yet_are_read_as_they_were() {
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _is = forced(kind);
        let card = VendorId::Cursor.spec().acp_quirks;
        assert_eq!(card.result_without_marks(&end_of_a_call_of_a_server()), None, "{kind:?}");
        let input = use_tool_input();
        assert_eq!(card.reword_call(&CallWords { title: "use_tool", kind: "other", meta: None, input: Some(&input), places: None }), None, "{kind:?}");
        let places = json!({"locations": [{"path": "notes.txt"}]});
        assert_eq!(card.reword_call(&CallWords { title: "Read `notes.txt`", kind: "read", meta: None, input: None, places: Some(&places) }), None, "{kind:?}");
        assert_eq!(card.read_result_without_numbers(READ_ANSWER), None, "{kind:?}");
    }
}
