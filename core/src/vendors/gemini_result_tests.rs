//! What Gemini CLI's card makes of the error of a call of a tool of a server, and of the words of a command that it moved to the background (`result_without_marks`). The frame of the error is the real one (Gemini CLI 0.68.0, the call of Cursio's `pane_list` whose answer failed its schema, frame 5 of
//! `traces/gemini/gemini_tools.jsonl`, which `acp::trace_tests` replays): the update that says the call failed has for its text the wrapper that the agent sent its model, the call and its arguments and the response with the error
//! in it, and the error's message is itself the JSON text of a list of what was wrong. The row says the one line that the first of them holds; the rest are the wrappers that do not parse.

use super::VendorId;
use serde_json::{Value, json};

fn made(update: &Value) -> Option<Value> {
    VendorId::Gemini.spec().acp_quirks.result_without_marks(update)
}

/// The words of the real failed call, as the wire has them.
const REAL: &str = r##"MCP tool 'pane_list' reported tool error for function call: {"name":"pane_list","args":{}} with response: [{"functionResponse":{"name":"pane_list","response":{"error":{"message":"[\n  {\n    \"expected\": \"record\",\n    \"code\": \"invalid_type\",\n    \"path\": [\n      \"structuredContent\"\n    ],\n    \"message\": \"Invalid input: expected record, received array\"\n  }\n]","isError":true}}}}]"##;

const LINE: &str = "Invalid input: expected record, received array";

fn failed(words: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "mcp_cursio_pane_list__mcp_cursio_pane_list_1796399407535_0",
        "status": "failed",
        "content": [{"type": "content", "content": {"type": "text", "text": words}}],
        "kind": "other",
    })
}

/// What the row says of a failed update with these words: the words of its first block, where the card changed it.
fn said_by(words: &str) -> Option<String> {
    made(&failed(words)).map(|update| update["content"][0]["content"]["text"].as_str().expect("a text").to_string())
}

/// The wrapper with `message` as the message of the error and `args` as what the call was given.
fn wrapper(message: &Value, args: &str) -> String {
    let response = json!([{"functionResponse": {"name": "pane_list", "response": {"error": {"message": message, "isError": true}}}}]);
    format!("MCP tool 'pane_list' reported tool error for function call: {{\"name\":\"pane_list\",\"args\":{args}}} with response: {response}")
}

#[test]
fn the_real_error_of_a_call_says_the_one_line_of_the_first_issue_and_not_the_wrapper_round_it() {
    assert_eq!(said_by(REAL).as_deref(), Some(LINE));
    // Only the words change: the call, its status and its kind are as the agent said them.
    let mut said = failed(REAL);
    said["content"][0]["content"]["text"] = json!(LINE);
    assert_eq!(made(&failed(REAL)), Some(said));
}

#[test]
fn the_message_is_the_first_of_a_list_of_issues_or_the_words_themselves_and_only_those() {
    let issues = |list: Value| wrapper(&json!(serde_json::to_string_pretty(&list).expect("JSON")), "{}");
    assert_eq!(said_by(&issues(json!([{"message": "first", "code": 1}, {"message": "second"}]))).as_deref(), Some("first"));
    assert_eq!(said_by(&issues(json!([{"message": "only one"}]))).as_deref(), Some("only one"));
    // A message that is plain words is the line, trimmed.
    assert_eq!(said_by(&wrapper(&json!("Something went wrong"), "{}")).as_deref(), Some("Something went wrong"));
    assert_eq!(said_by(&wrapper(&json!("  words \n"), "{}")).as_deref(), Some("words"));
    assert_eq!(said_by(&wrapper(&json!("42"), "{}")).as_deref(), Some("42"));
    // What the call was given is left out whatever it is, and a mark inside the arguments does not mislead the cut.
    assert_eq!(said_by(&wrapper(&json!("bad"), r#"{"machine":"with response: [1]"}"#)).as_deref(), Some("bad"));
    assert_eq!(said_by(&wrapper(&json!("bad"), r#"{"q":"with response: x","n":[1,2]}"#)).as_deref(), Some("bad"));
    // A list whose first issue is followed by something that has no message is not a list of issues: whole.
    assert_eq!(said_by(&issues(json!([{"message": "first"}, {"code": 2}]))), None);
    // A list that is empty, one whose first entry has no message or a message that is no text, one of things that are no objects, and an object in place of a list.
    for list in [json!([]), json!([{"code": 1}]), json!([{"message": 7}]), json!([{"message": null}]), json!([1, 2]), json!(["message"]), json!([[]])] {
        assert_eq!(said_by(&issues(list.clone())), None, "{list}");
    }
    assert_eq!(said_by(&wrapper(&json!(r#"{"code": 1, "message": "an object"}"#), "{}")), None);
    // A message with nothing in it, or only blanks, or a list of issues whose first has none.
    for message in ["", "   ", "\n"] {
        assert_eq!(said_by(&wrapper(&json!(message), "{}")), None, "{message:?}");
    }
    assert_eq!(said_by(&issues(json!([{"message": "  "}]))), None);
}

#[test]
fn a_wrapper_that_does_not_parse_or_lacks_a_key_of_it_is_left_whole() {
    let call = r#"MCP tool 'pane_list' reported tool error for function call: {"name":"pane_list","args":{}}"#;
    let good = r#"[{"functionResponse":{"name":"pane_list","response":{"error":{"message":"bad","isError":true}}}}]"#;
    // The same words with their own response are read (the shape of the check below).
    assert_eq!(said_by(&format!("{call} with response: {good}")).as_deref(), Some("bad"));
    let cases: Vec<String> = vec![
        // No `with response`, a mark that is not followed by a response, and one that is cut.
        call.to_string(),
        format!("{call} with"),
        format!("{call} with response:"),
        format!("{call} with response: "),
        format!("{call} with response: {}", &good[..good.len() - 1]),
        format!("{call} with response: {}", &good[..20]),
        // A tail that is not JSON, JSON that is not an array, and an array with nothing in it.
        format!("{call} with response: not json"),
        format!("{call} with response: {{\"functionResponse\": 1}}"),
        format!("{call} with response: \"words\""),
        format!("{call} with response: null"),
        format!("{call} with response: []"),
        format!("{call} with response: [] and more"),
        format!("{call} with response: {good} and more"),
        // The path of keys with a key missing, or of the wrong kind, at each step.
        format!("{call} with response: [{{}}]"),
        format!("{call} with response: [null]"),
        format!("{call} with response: [{{\"functionResponse\":null}}]"),
        format!("{call} with response: [{{\"functionResponse\":{{}}}}]"),
        format!("{call} with response: [{{\"functionResponse\":{{\"response\":{{}}}}}}]"),
        format!("{call} with response: [{{\"functionResponse\":{{\"response\":{{\"error\":{{}}}}}}}}]"),
        format!("{call} with response: [{{\"functionResponse\":{{\"response\":{{\"error\":{{\"isError\":true}}}}}}}}]"),
        format!("{call} with response: [{{\"functionResponse\":{{\"response\":{{\"error\":{{\"message\":5}}}}}}}}]"),
        format!("{call} with response: [{{\"functionResponse\":{{\"response\":{{\"error\":\"bad\"}}}}}}]"),
        format!("{call} with response: [{{\"functionResponse\":{{\"response\":{{\"output\":\"bad\"}}}}}}]"),
        // The words that make it a wrapper are not all there.
        format!("MCP tool 'pane_list' failed for function call: {{\"name\":\"pane_list\"}} with response: {good}"),
        format!("MCP tool pane_list reported tool error with response: {good}"),
        format!(" MCP tool 'pane_list' reported tool error for function call: {{}} with response: {good}"),
        format!("mcp tool 'pane_list' reported tool error for function call: {{}} with response: {good}"),
        format!("Tool 'pane_list' reported tool error for function call: {{}} with response: {good}"),
        format!("The agent said: MCP tool 'pane_list' reported tool error for function call: {{}} with response: {good}"),
        // No words at all.
        String::new(),
        "\n".to_string(),
        "with response: [{}]".to_string(),
    ];
    for words in &cases {
        assert_eq!(said_by(words), None, "{words:?}");
    }
}

#[test]
fn only_a_call_that_failed_has_its_wrapper_taken_off_and_only_in_the_blocks_that_are_one() {
    for status in [json!("completed"), json!("in_progress"), json!("pending"), json!(null), json!(7)] {
        let mut update = failed(REAL);
        update["status"] = status.clone();
        assert_eq!(made(&update), None, "a call whose status is {status}");
    }
    let mut no_status = failed(REAL);
    no_status.as_object_mut().expect("an object").remove("status");
    assert_eq!(made(&no_status), None);
    // The blocks of a failed update that are not the wrapper stay where they are.
    let mut update = failed("a note first");
    update["content"].as_array_mut().expect("a list").push(json!({"type": "content", "content": {"type": "text", "text": REAL}}));
    update["content"].as_array_mut().expect("a list").push(json!({"type": "text", "text": "a note last"}));
    let said = made(&update).expect("one block is the wrapper");
    assert_eq!(said["content"][0]["content"]["text"], json!("a note first"));
    assert_eq!(said["content"][1]["content"]["text"], json!(LINE));
    assert_eq!(said["content"][2], json!({"type": "text", "text": "a note last"}));
    // A block that is the text itself, with no wrapper, is read the same way.
    let plain = json!({"status": "failed", "content": [{"type": "text", "text": REAL}]});
    assert_eq!(made(&plain).map(|update| update["content"].clone()), Some(json!([{"type": "text", "text": LINE}])));
}

#[test]
fn an_update_that_has_no_content_to_read_is_left_alone() {
    for update in [
        json!({}),
        json!(null),
        json!("failed"),
        json!({"status": "failed"}),
        json!({"status": "failed", "content": null}),
        json!({"status": "failed", "content": []}),
        json!({"status": "failed", "content": REAL}),
        json!({"status": "failed", "content": {"type": "text", "text": REAL}}),
        json!({"status": "failed", "content": [null, 1, "x", []]}),
        json!({"status": "failed", "content": [{"type": "content", "content": REAL}]}),
        json!({"status": "failed", "content": [{"type": "content", "content": {"type": "text", "text": 7}}]}),
        json!({"status": "failed", "rawOutput": REAL}),
    ] {
        assert_eq!(made(&update), None, "{update}");
    }
}

#[test]
fn no_other_card_reads_the_wrapper_as_gemini_does() {
    for id in VendorId::ALL {
        assert_eq!(id.spec().acp_quirks.result_without_marks(&failed(REAL)).is_some(), id == VendorId::Gemini, "{}", id.spec().key);
    }
}

/// The words that end the call of a command that Gemini CLI moved to the background, as the real run of 0.68.0 gave them (`acp::tests::background_commands`).
const BACKGROUND: &str = "Command moved to background (PID: 79292). Output hidden. Press Ctrl+B to view.";

fn completed(words: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "run_shell_command-1",
        "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": words}}],
    })
}

#[test]
fn the_words_of_a_command_that_went_to_the_background_lose_the_sentence_that_names_a_key_of_the_agents_screen() {
    let line = "Command moved to background (PID: 79292). Output hidden.";
    let mut want = completed(BACKGROUND);
    want["content"][0]["content"]["text"] = json!(line);
    // Only the words change: the call and its status are as the agent said them.
    assert_eq!(made(&completed(BACKGROUND)), Some(want));
    // The words as a block of text of their own, and in a list of blocks of which one is that.
    let plain = json!({"status": "completed", "content": [{"type": "text", "text": BACKGROUND}]});
    assert_eq!(made(&plain).map(|update| update["content"].clone()), Some(json!([{"type": "text", "text": line}])));
    let mut update = completed("a note first");
    update["content"].as_array_mut().expect("a list").push(json!({"type": "content", "content": {"type": "text", "text": BACKGROUND}}));
    let said = made(&update).expect("one block is that");
    assert_eq!((&said["content"][0]["content"]["text"], &said["content"][1]["content"]["text"]), (&json!("a note first"), &json!(line)));
}

#[test]
fn words_that_only_look_like_those_of_a_command_in_the_background_are_what_a_command_printed() {
    for words in [
        "Command moved to background (PID: 79292). Output hidden.",
        "Command moved to background (PID: 79292). Output hidden. Press Ctrl+B to view",
        "Command moved to background (PID: 79292). Output hidden. Press Ctrl+B to view. Now.",
        "Command moved to background (PID: 79292). Output hidden. Press Ctrl+B to view.\nthen it printed",
        "it printed: Command moved to background (PID: 79292). Output hidden. Press Ctrl+B to view.",
        " Command moved to background (PID: 79292). Output hidden. Press Ctrl+B to view.",
        "Output hidden. Press Ctrl+B to view.",
        "Press Ctrl+B to view.",
        " Press Ctrl+B to view.",
        "",
    ] {
        assert_eq!(made(&completed(words)), None, "{words:?}");
    }
    // A call that did not end well says what it says, and a frame with nothing to read is left alone.
    for status in ["in_progress", "pending"] {
        let mut update = completed(BACKGROUND);
        update["status"] = json!(status);
        assert_eq!(made(&update), None, "a call whose status is {status}");
    }
    let mut failed_call = completed(BACKGROUND);
    failed_call["status"] = json!("failed");
    assert_eq!(made(&failed_call), None);
    for update in [json!({"status": "completed"}), json!({"status": "completed", "content": null}), json!({"status": "completed", "content": BACKGROUND}), json!({"status": "completed", "content": [null, 1, BACKGROUND]})] {
        assert_eq!(made(&update), None, "{update}");
    }
}

#[test]
fn no_other_card_leaves_out_the_sentence_that_gemini_cli_ends_a_command_in_the_background_with() {
    for id in VendorId::ALL {
        assert_eq!(id.spec().acp_quirks.result_without_marks(&completed(BACKGROUND)).is_some(), id == VendorId::Gemini, "{}", id.spec().key);
    }
}
