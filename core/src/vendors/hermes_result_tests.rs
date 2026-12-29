//! What Hermes Agent's card leaves out of a result (`result_without_marks`). The frames are the real ones (Hermes Agent 0.23.2, the call of Cursio's `pane_list` and the `tool_describe` that came before it, frames 5
//! and 7 of `traces/hermes/hermes_tools.jsonl`, which `acp::trace_tests` replays): the adapter heads a result with the name that the model knows the tool by and the word `result`, and writes the result as a bullet,
//! `- **result:** []`; the answer of `tool_describe` is the schema of the tool in nested bullets. The rest are the texts that only look like those. The same call is titled `tool_describe: Reading tool details
//! · 1 tool` (frame 4 of that trace), which `reword_call` says as the words after the name of the tool: the tests of that are at the end.

use super::{CallWords, Reworded, VendorId};
use serde_json::{Value, json};

fn made(update: &Value) -> Option<Value> {
    VendorId::Hermes.spec().acp_quirks.result_without_marks(update)
}

fn block(words: &str) -> Value {
    json!({"content": {"text": words, "type": "text"}, "type": "content"})
}

/// An update of a completed call whose content is the blocks given.
fn update_of(blocks: Vec<Value>) -> Value {
    json!({"content": blocks, "kind": "other", "status": "completed", "toolCallId": "call_5c762abe8ca748da9f32ad90", "sessionUpdate": "tool_call_update"})
}

fn said_by(words: &str) -> Option<Value> {
    made(&update_of(vec![block(words)]))
}

/// The words of the first block of an update, or none where it has no block.
fn first_words(update: &Value) -> Option<&str> {
    update["content"].as_array()?.first()?.pointer("/content/text")?.as_str()
}

const NAME: &str = "mcp__editor_cursio_86ff2559__pane_list";

/// The answer of the real `tool_describe` (frame 5): the schema of one tool in nested bullets.
const DESCRIBED: &str = "tool_describe result\n- **tools:**\n  - **mcp__editor_cursio_86ff2559__pane_list:**\n    - **description:** The terminal panes Cursio is running.\n    - **parameters:**\n      - **type:** object\n      - **properties:** {\"machine\": {\"type\": \"string\"}}";

#[test]
fn the_real_result_of_a_call_is_the_result_alone_without_the_tools_name_and_the_bullet() {
    let said = said_by(&format!("{NAME} result\n- **result:** []")).expect("the adapter's shape");
    assert_eq!(first_words(&said), Some("[]"));
    // Only the text of the block is changed.
    let mut same = update_of(vec![block("[]")]);
    same["sessionUpdate"] = json!("tool_call_update");
    assert_eq!(said, same);
    // What the tool returned is kept to the byte: a list that has something in it, words with line breaks, and a result whose own first words are the mark.
    for result in ["[{\"id\": 1}]", "line one\nline two\n", "- **result:** inside", "result", "  padded  ", "a \u{2014} b"] {
        let said = said_by(&format!("{NAME} result\n- **result:** {result}")).unwrap_or_else(|| panic!("{result:?}"));
        assert_eq!(first_words(&said), Some(result), "{result:?}");
    }
}

#[test]
fn a_result_of_a_tool_that_has_a_name_of_its_own_is_cut_the_same_way_and_the_name_is_any_one_word() {
    for name in ["read_file", "terminal", "mcp__github__search_issues", "a"] {
        let said = said_by(&format!("{name} result\n- **result:** ok")).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(first_words(&said), Some("ok"), "{name}");
    }
}

#[test]
fn the_answer_of_tool_describe_is_the_models_and_the_row_says_none_of_it() {
    let said = said_by(DESCRIBED).expect("the real answer");
    assert_eq!(said["content"], json!([]), "the block that said nothing is no block");
    // The rest of the frame is as it came: its status and its call.
    assert_eq!(said["status"], json!("completed"));
    assert_eq!(said["toolCallId"], json!("call_5c762abe8ca748da9f32ad90"));
    // The words of the real frame in full, as the wire has them.
    let real = "tool_describe result\n- **tools:**\n  - **mcp__editor_cursio_86ff2559__pane_list:**\n    - **description:** The terminal panes Cursio is running, and how the agent in each is: working, waiting (for the user), done or error, with what it is doing. The other pane_* tools take a pane by the number this shows, or by its name. To wait for helpers do not call this again and again: `pane_wait` once for all of them.\n    - **parameters:**\n      - **type:** object\n      - **properties:** {\"machine\": {\"type\": \"string\", \"description\": \"Another computer of the config ([[machine]]) to do this on; this one when left out.\"}}";
    assert_eq!(said_by(real).map(|update| update["content"].clone()), Some(json!([])));
}

#[test]
fn a_text_that_is_not_exactly_the_adapters_shape_is_left_as_it_came() {
    let cases: Vec<String> = vec![
        // A result without its first line, the mark in the middle of words, the mark after other words.
        "- **result:** []".into(),
        "[]".into(),
        "some words\n- **result:** []".into(),
        format!("{NAME} is a tool of the editor\n- **result:** []"),
        format!("The line is {NAME} result\n- **result:** []"),
        // A tool's name at the start of words that go on.
        format!("{NAME} returned an empty list"),
        format!("{NAME} result: []"),
        format!("{NAME} results\n- **result:** []"),
        format!("{NAME}  result\n- **result:** []"),
        format!("{NAME} result \n- **result:** []"),
        format!("{NAME} result\r\n- **result:** []"),
        format!("{NAME} result\n\n- **result:** []"),
        format!("{NAME} result\n- **result:**[]"),
        format!("{NAME} result\n- **result:**"),
        format!("{NAME} result\n* **result:** []"),
        format!("{NAME} result\n -  **result:** []"),
        format!("{NAME} result\n- **results:** []"),
        format!("{NAME} result\n- **error:** boom"),
        format!("{NAME} result\n  - **result:** []"),
        // No name, a name with a space in it, and a first line that is only the word.
        " result\n- **result:** []".into(),
        "result\n- **result:** []".into(),
        "two words result\n- **result:** []".into(),
        // A first line and nothing else, with and without its line break.
        format!("{NAME} result"),
        format!("{NAME} result\n"),
        // The describe answer without its first bullet, and another tool's name at its place.
        "tool_describe result\n".into(),
        "tool_describe result".into(),
        "tool_describe result\n- **error:** unknown tool".into(),
        "tool_describe result\n  - **tools:**".into(),
        "tool_describe results\n- **tools:**\n  - **x:**".into(),
        "tool_describes result\n- **tools:**\n  - **x:**".into(),
        // Nothing at all.
        String::new(),
        "\n".into(),
    ];
    for words in &cases {
        assert_eq!(said_by(words), None, "{words:?}");
    }
}

#[test]
fn a_result_with_no_words_after_the_mark_is_an_empty_result_and_the_row_says_nothing() {
    let said = said_by(&format!("{NAME} result\n- **result:** ")).expect("the mark with nothing after it");
    assert_eq!(said["content"], json!([]));
}

#[test]
fn an_update_that_has_no_content_to_read_is_left_alone() {
    for update in [
        json!({}),
        json!(null),
        json!("a string"),
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed"}),
        json!({"content": null}),
        json!({"content": "words"}),
        json!({"content": {"type": "text", "text": "mcp__x result\n- **result:** []"}}),
        json!({"content": []}),
        json!({"content": [null, 1, "x", []]}),
        json!({"content": [{"type": "content", "content": "words"}]}),
        json!({"content": [{"type": "content", "content": {"type": "text", "text": 7}}]}),
        json!({"content": [{"type": "content"}]}),
        json!({"rawOutput": {"output": "mcp__x result\n- **result:** []"}}),
    ] {
        assert_eq!(made(&update), None, "{update}");
    }
}

#[test]
fn only_the_blocks_of_the_adapters_shape_are_cut_and_the_others_stay_where_they_are() {
    let update = update_of(vec![block("a note first"), block(&format!("{NAME} result\n- **result:** []")), block(DESCRIBED), block("a note last")]);
    let said = made(&update).expect("two blocks are the adapter's");
    assert_eq!(said["content"], json!([block("a note first"), block("[]"), block("a note last")]));
    // A block that is the text itself, with no wrapper, is read the same way.
    let plain = json!({"content": [{"type": "text", "text": format!("{NAME} result\n- **result:** 3")}]});
    assert_eq!(made(&plain).map(|update| update["content"].clone()), Some(json!([{"type": "text", "text": "3"}])));
}

#[test]
fn no_other_card_reads_the_text_as_hermes_does() {
    let update = update_of(vec![block(&format!("{NAME} result\n- **result:** []"))]);
    for id in VendorId::ALL {
        assert_eq!(id.spec().acp_quirks.result_without_marks(&update).is_some(), id == VendorId::Hermes, "{}", id.spec().key);
    }
}

fn titled(card: VendorId, title: &str) -> Option<Reworded> {
    card.spec().acp_quirks.reword_call(&CallWords { title, kind: "other", meta: None, input: None, places: None })
}

#[test]
fn the_title_of_the_call_that_looks_a_tool_up_is_the_words_after_the_name_of_the_tool() {
    // Frame 4 of the real wire, and a title with more of the same words: the middle dot and the count are the agent's own.
    assert_eq!(titled(VendorId::Hermes, "tool_describe: Reading tool details \u{b7} 1 tool"), Some(Reworded::titled("Reading tool details \u{b7} 1 tool")));
    assert_eq!(titled(VendorId::Hermes, "tool_describe: Reading tool details \u{b7} 3 tools"), Some(Reworded::titled("Reading tool details \u{b7} 3 tools")));
    // Space round the title and between the colon and the words does not matter to the words.
    assert_eq!(titled(VendorId::Hermes, "  tool_describe:   Reading tool details \u{b7} 1 tool \n"), Some(Reworded::titled("Reading tool details \u{b7} 1 tool")));
}

#[test]
fn a_title_that_only_looks_like_the_name_of_that_tool_before_words_is_the_agents_own() {
    for title in [
        "tool_describe",
        "tool_describe:",
        "tool_describe: ",
        "tool_describe:   \t",
        "tool_describe:Reading tool details",
        "tool_describe - Reading tool details",
        "tool_describes: Reading tool details",
        "Tool_describe: Reading tool details",
        "my_tool_describe: Reading tool details",
        " x tool_describe: Reading tool details",
        "tool_describe : Reading tool details",
        "tool_describe: Reading\ntool details",
        "tool_describe: Reading\u{7} tool details",
        "",
    ] {
        assert_eq!(titled(VendorId::Hermes, title), None, "{title:?}");
    }
}

#[test]
fn no_other_card_says_the_title_of_that_call_so() {
    for id in VendorId::ALL {
        let said = titled(id, "tool_describe: Reading tool details \u{b7} 1 tool");
        assert_eq!(said.is_some(), id == VendorId::Hermes, "{}", id.spec().key);
    }
}
