//! What Grok's card makes of the end of a call of a tool of a server (`result_without_marks`). The frame is the real one: Grok Build 1.0.89 ended its call of Cursio's `pane_list` with an update that has NO `content`
//! and says the result in `rawOutput` (`output` is an object, and the words are under `OkayOutput`), which the engine reads only where `output` is text, so the row of the call said nothing. The whole wire is
//! `traces/grok/grok_tools.jsonl` (frame 11), which `acp::trace_tests` replays; the rest are the hostile shapes that look like it.

use super::VendorId;
use serde_json::{Value, json};

fn made(update: &Value) -> Option<Value> {
    VendorId::Grok.spec().acp_quirks.result_without_marks(update)
}

/// The end of the real call, as the card is given it (the `_meta` of the notification is not part of the update).
fn real_end() -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "call_e0766d7c249b46ecab8edd4d",
        "status": "completed",
        "rawOutput": {"type": "MCP", "tool_name": "pane_list", "server_name": "cursio", "output": {"OkayOutput": "[]"}},
    })
}

/// The same end with `output` as given.
fn with_output(output: Value) -> Value {
    let mut update = real_end();
    update["rawOutput"]["output"] = output;
    update
}

fn words_block(words: &str) -> Value {
    json!({"type": "content", "content": {"type": "text", "text": words}})
}

#[test]
fn the_real_end_of_a_call_of_a_tool_of_a_server_says_its_result_as_content_and_changes_nothing_else() {
    let mut said = real_end();
    said["content"] = json!([words_block("[]")]);
    assert_eq!(made(&real_end()), Some(said));
    // The words are whatever the tool returned, as they stand: JSON of a list that has something in it, and words with line breaks.
    let list = r#"[{"id": 1, "state": "working"}]"#;
    let made_of = made(&with_output(json!({"OkayOutput": list}))).expect("words under OkayOutput");
    assert_eq!(made_of["content"], json!([words_block(list)]));
    assert_eq!(made_of["rawOutput"]["output"], json!({"OkayOutput": list}), "the output is as the agent said it");
    let lines = "one\ntwo\n";
    assert_eq!(made(&with_output(json!({"OkayOutput": lines})))
        .map(|update| update["content"][0]["content"]["text"].clone()), Some(json!(lines)));
}

#[test]
fn an_output_that_is_text_has_no_okay_output_or_one_that_is_not_text_is_left_as_it_came() {
    // Text is what the engine reads as it always did.
    assert_eq!(made(&with_output(json!("plain words"))), None);
    assert_eq!(made(&with_output(json!(""))), None);
    // An object with no `OkayOutput`, with one that is not text, and with the name of another variant.
    for output in [
        json!({}),
        json!({"ErrOutput": "boom"}),
        json!({"okayoutput": "[]"}),
        json!({"OkayOutput": null}),
        json!({"OkayOutput": 7}),
        json!({"OkayOutput": true}),
        json!({"OkayOutput": ["[]"]}),
        json!({"OkayOutput": {"text": "[]"}}),
        json!([{"OkayOutput": "[]"}]),
        json!(null),
        json!(7),
    ] {
        assert_eq!(made(&with_output(output.clone())), None, "{output}");
    }
}

#[test]
fn an_okay_output_with_no_words_in_it_says_nothing_and_the_row_stays_as_it_was() {
    for words in ["", " ", "\n", " \t\r\n "] {
        assert_eq!(made(&with_output(json!({"OkayOutput": words}))), None, "{words:?}");
    }
}

#[test]
fn an_update_that_has_no_raw_output_of_that_shape_at_all_is_left_alone() {
    let mut no_output = real_end();
    no_output["rawOutput"].as_object_mut().expect("an object").remove("output");
    for update in [
        no_output,
        json!({}),
        json!(null),
        json!("a string"),
        json!([1, 2]),
        json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "use_tool"}),
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "rawOutput": null}),
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "rawOutput": "words"}),
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "rawOutput": ["OkayOutput"]}),
        // A call that failed with words in its content and nothing of the shape that was seen (`rawOutput` has no `output`, no `error` word and no `message`): left as it came.
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "failed", "content": [words_block("it broke")], "rawOutput": {"code": 7}}),
    ] {
        assert_eq!(made(&update), None, "{update}");
    }
}

#[test]
fn words_that_the_content_has_already_are_what_the_row_says() {
    let mut said = real_end();
    said["content"] = json!([words_block("what the content says")]);
    assert_eq!(made(&said), None, "the words of the content stand");
    // A block that is the text itself, with no wrapper, and a content that is one block and not a list, are words as well.
    said["content"] = json!([{"type": "text", "text": "plain block"}]);
    assert_eq!(made(&said), None);
    said["content"] = words_block("one block");
    assert_eq!(made(&said), None);
    // A content that has nothing to say (an empty list, blocks with empty or blank text, a block that is no text) takes the words of the result, and keeps what it had.
    for content in [json!([]), json!([words_block("")]), json!([words_block("  \n")]), json!([{"type": "image", "data": "x"}])] {
        let mut empty = real_end();
        empty["content"] = content.clone();
        let made_of = made(&empty).unwrap_or_else(|| panic!("a content with no words: {content}"));
        let blocks = made_of["content"].as_array().expect("a list");
        assert_eq!(blocks.last(), Some(&words_block("[]")), "{content}");
        assert_eq!(blocks.len(), content.as_array().map_or(0, Vec::len) + 1, "what the content had is kept: {content}");
    }
}

/// The message that Grok refused the first call of `pane_list` with: the name was not `server__tool`.
const REFUSED: &str = "'pane_list' is not a valid MCP tool name. Tool names must be qualified as `server__tool` (e.g., `linear__save_issue`). Use `search_tool` to discover available tools.";

/// The end of that call as the real wire has it (`traces/grok/grok_tools.jsonl`, frame 6): `rawOutput` has the message, and the content has it again after the line that names the call.
fn real_refusal() -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "call_f61c470aed5144399ee5f30f",
        "status": "failed",
        "content": [words_block(&format!("Tool `pane_list` failed via `use_tool`: {REFUSED}"))],
        "rawOutput": {"error": "tool_execution_failed", "message": REFUSED},
    })
}

#[test]
fn the_real_refusal_of_a_call_says_the_message_and_not_the_line_that_names_the_call() {
    let said = made(&real_refusal()).expect("the refusal");
    assert_eq!(said["content"], json!([words_block(REFUSED)]));
    // Nothing of the update but the words of its content is changed, and the block is the block that Grok sent, with its words written over.
    let mut as_sent = said.clone();
    as_sent["content"] = real_refusal()["content"].clone();
    assert_eq!(as_sent, real_refusal());
    // The block as the text itself, with no wrapper, is read as well; the message is trimmed on both sides.
    let mut plain = real_refusal();
    plain["content"] = json!([{"type": "text", "text": format!("Tool `x` failed via `use_tool`: {REFUSED}\n")}]);
    plain["rawOutput"]["message"] = json!(format!("  {REFUSED}\n"));
    assert_eq!(made(&plain).map(|update| update["content"].clone()), Some(json!([{"type": "text", "text": REFUSED}])));
}

#[test]
fn a_failed_call_that_is_not_the_refusal_that_was_seen_is_left_as_it_came() {
    let with = |change: &dyn Fn(&mut Value)| {
        let mut update = real_refusal();
        change(&mut update);
        update
    };
    let line = |text: &str| json!([words_block(text)]);
    let cases = [
        ("it did not fail", with(&|u| u["status"] = json!("completed"))),
        ("no status", with(&|u| drop(u.as_object_mut().expect("an object").remove("status")))),
        ("another word for failed", with(&|u| u["status"] = json!("Failed"))),
        ("no error word", with(&|u| drop(u["rawOutput"].as_object_mut().expect("an object").remove("error")))),
        ("an error that is no word", with(&|u| u["rawOutput"]["error"] = json!(7))),
        ("no message", with(&|u| drop(u["rawOutput"].as_object_mut().expect("an object").remove("message")))),
        ("a message that is no word", with(&|u| u["rawOutput"]["message"] = json!({"text": REFUSED}))),
        ("a blank message", with(&|u| u["rawOutput"]["message"] = json!("  \n"))),
        ("no raw output", with(&|u| drop(u.as_object_mut().expect("an object").remove("rawOutput")))),
        ("no content", with(&|u| drop(u.as_object_mut().expect("an object").remove("content")))),
        ("a content that is no list", with(&|u| u["content"] = words_block("x"))),
        ("an empty content", with(&|u| u["content"] = json!([]))),
        ("two blocks", with(&|u| u["content"] = json!([words_block(&format!("Tool `pane_list` failed via `use_tool`: {REFUSED}")), words_block("more")]))),
        ("a block that is no text", with(&|u| u["content"] = json!([{"type": "image", "data": "x"}]))),
        ("the message with no line before it", with(&|u| u["content"] = line(REFUSED))),
        ("another message after the line", with(&|u| u["content"] = line("Tool `pane_list` failed via `use_tool`: something else"))),
        ("words after the message", with(&|u| u["content"] = line(&format!("Tool `pane_list` failed via `use_tool`: {REFUSED} Try again.")))),
        ("words before the line", with(&|u| u["content"] = line(&format!("Note. Tool `pane_list` failed via `use_tool`: {REFUSED}")))),
        ("a line with other words", with(&|u| u["content"] = line(&format!("Tool `pane_list` failed via `search_tool`: {REFUSED}")))),
        ("a line with no marks", with(&|u| u["content"] = line(&format!("Tool pane_list failed via use_tool: {REFUSED}")))),
        ("a line with no space after the colon", with(&|u| u["content"] = line(&format!("Tool `pane_list` failed via `use_tool`:{REFUSED}")))),
    ];
    for (name, update) in cases {
        assert_eq!(made(&update), None, "{name}: {update}");
    }
}

#[test]
fn no_other_card_reads_the_end_of_the_call_as_grok_does() {
    for id in VendorId::ALL {
        let said = id.spec().acp_quirks.result_without_marks(&real_end());
        assert_eq!(said.is_some(), id == VendorId::Grok, "{}", id.spec().key);
    }
}
