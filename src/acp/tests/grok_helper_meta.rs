//! The bookkeeping line of Grok's helper call. SEEN on 1.0.89 (a real helper turn): the `completed` update of the `spawn_subagent` call has `rawOutput {type: "SubagentCompleted", output, subagent_id, subagent_type}` and a
//! text that ends with the line `<subagent_meta>id=..., tool_calls=1, turns=1, duration_ms=5239</subagent_meta>`, which is the program's own bookkeeping and no part of what the helper said; the card of the call showed it
//! with the helper's words. The frames here are a stand-in made of the shape that the unified `cursor-agent` recorded for the same call (`cursor_unified_helper.rs`), with the output of Grok's (no run of a real agent).

use super::helper_card_support::*;
use super::*;
use crate::vendors::VendorId;

const CALL: &str = "call-7c1d5e2a-3b4f-4a6d-9e8f-0a1b2c3d4e5f-1";
const HELPER: &str = "5d0b2a9e-6f41-4c3d-8a17-9b6e5c4d3f20";
const PROMPT: &str = "Compute 6 times 7. Reply with only the integer result, nothing else.";
const LINE: &str = "<subagent_meta>id=5d0b2a9e-6f41-4c3d-8a17-9b6e5c4d3f20, tool_calls=1, turns=1, duration_ms=5239</subagent_meta>";

fn marked() -> Value {
    json!({"x.ai/tool": {"version": 1, "name": "spawn_subagent", "kind": "task", "namespace": "grok_build", "label": "Subagent", "read_only": false}})
}

fn begins() -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": CALL, "title": "spawn_subagent",
        "rawInput": {"prompt": PROMPT, "description": "Compute 6 times 7"}, "_meta": marked(),
    })
}

/// The update that ends the call, with `text` as its words and `raw` as its `rawOutput`.
fn ends(text: &str, raw: Value) -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": CALL, "kind": "other", "status": "completed", "title": "Compute 6 times 7",
        "content": [{"type": "content", "content": {"type": "text", "text": text}}],
        "rawInput": {"prompt": PROMPT, "description": "Compute 6 times 7"}, "rawOutput": raw, "_meta": marked(),
    })
}

/// What Grok's `rawOutput` says: the helper's words, who it was and what kind, and no numbers.
fn grok_output(words: &str) -> Value {
    json!({"type": "SubagentCompleted", "output": words, "subagent_id": HELPER, "subagent_type": "general-purpose"})
}

/// What the window was told when the call began and then ended with `text`, in a Thread of `vendor`.
fn told_with(vendor: VendorId, text: &str, raw: Value) -> Vec<chat::Event> {
    let mut talk = at_work(vendor);
    talk.update(begins());
    talk.update(ends(text, raw));
    talk.heard()
}

#[test]
fn the_trailing_line_is_taken_out_of_the_output_and_the_words_stay_whole() {
    let told = told_with(VendorId::Grok, &format!("42\n\n{LINE}"), grok_output("42"));
    assert_eq!(endings(&told, CALL), [(true, "42".to_string())], "the helper's words without the program's bookkeeping: {told:?}");
    assert!(!format!("{told:?}").contains("subagent_meta"), "nowhere in what the window was told: {told:?}");
    // Words of several lines stay as they are, line for line (a row of the Thread leaves out a line with nothing in it, whatever the agent says).
    let words = "It has two parts.\n\n- the first\n- the second";
    let told = told_with(VendorId::Grok, &format!("{words}\n\n{LINE}\n"), grok_output(words));
    assert_eq!(endings(&told, CALL), [(true, "It has two parts.\n- the first\n- the second".to_string())], "{told:?}");
}

/// The block that the `grok` of 2026-12-06 writes under the line (a real helper turn: the text ends `...</subagent_meta>` and a blank line, then `<subagent_result>`, the helper's id and how to go on with it,
/// `</subagent_result>`; its `rawOutput` holds the helper's words alone and the numbers as fields).
fn result_block() -> String {
    format!("<subagent_result>\nsubagent_id: {HELPER}\nTo continue this subagent's conversation, use resume_from=\"{HELPER}\".\n</subagent_result>")
}

#[test]
fn the_result_block_under_the_line_goes_with_it_and_the_helper_s_words_stay_whole() {
    let told = told_with(VendorId::Grok, &format!("42\n\n{LINE}\n\n{}", result_block()), grok_output("42"));
    assert_eq!(endings(&told, CALL), [(true, "42".to_string())], "the words of the helper and nothing of the program's two blocks: {told:?}");
    let shown = format!("{told:?}");
    assert!(!shown.contains("subagent_meta") && !shown.contains("subagent_result") && !shown.contains("resume_from"), "nowhere in what the window was told: {shown}");
    // Words of several lines stay line for line, and a final newline after the block changes nothing.
    let words = "It has two parts.\n\n- the first\n- the second";
    let told = told_with(VendorId::Grok, &format!("{words}\n\n{LINE}\n\n{}\n", result_block()), grok_output(words));
    assert_eq!(endings(&told, CALL), [(true, "It has two parts.\n- the first\n- the second".to_string())], "{told:?}");
    // The roster's numbers come from the line even when the block stands under it.
    let told = told_with(VendorId::Grok, &format!("42\n\n{LINE}\n\n{}", result_block()), grok_output("42"));
    let helpers = roster(&told);
    let glance = helpers[0].glance.as_ref().expect("the numbers");
    assert_eq!((glance.tool_count, glance.millis), (1, 5239), "{helpers:?}");
}

#[test]
fn a_result_block_that_only_stands_near_the_line_leaves_the_text_whole() {
    for words in [
        // The block with no line before it: nothing says the block is the program's.
        format!("42\n\n{}", result_block()),
        // The line is in the middle and the words go on after the block.
        format!("42\n\n{LINE}\n\n{}\n\nand then it said more", result_block()),
        // The block is opened twice, or opened in the middle of a line of words.
        format!("42\n\n{LINE}\n\n<subagent_result>\n{}", result_block()),
        "42 <subagent_result>\nsubagent_id: x\n</subagent_result>".to_string(),
        // The block is closed and never opened.
        format!("42\n\n{LINE}\n\nsubagent_id: x\n</subagent_result>"),
    ] {
        let told = told_with(VendorId::Grok, &words, grok_output(&words));
        // A row of the Thread leaves out a line with nothing in it, so that is the only change that the text may show.
        let kept = words.lines().filter(|line| !line.trim().is_empty()).collect::<Vec<_>>().join("\n");
        assert_eq!(endings(&told, CALL), [(true, kept)], "{words:?}: {told:?}");
    }
}

#[test]
fn a_helper_that_said_nothing_has_the_line_out_and_nothing_in_its_place() {
    let told = told_with(VendorId::Grok, LINE, grok_output(""));
    assert_eq!(endings(&told, CALL), [(true, String::new())], "{told:?}");
}

#[test]
fn an_output_that_only_mentions_the_tag_stays_whole() {
    for words in [
        "The helper wrote <subagent_meta>id=1</subagent_meta> in its notes, and that is all.",
        "see <subagent_meta>id=1, tool_calls=1</subagent_meta>",
        "<subagent_meta>id=1, tool_calls=1</subagent_meta> is what its notes end with.",
        "<subagent_meta>id=1, tool_calls=1",
        "id=1, tool_calls=1</subagent_meta>",
        "<subagent_meta>id=1</subagent_meta> and <subagent_meta>id=2</subagent_meta>",
        // The line is in the middle, with words after it: it is not at the end.
        "42\n<subagent_meta>id=1, tool_calls=1</subagent_meta>\nand then it said more",
    ] {
        let told = told_with(VendorId::Grok, words, grok_output(words));
        assert_eq!(endings(&told, CALL), [(true, words.to_string())], "{words:?}: {told:?}");
    }
}

#[test]
fn another_agents_text_with_the_same_line_stays() {
    // The quirk is Grok's: the same frames in a Thread of any other agent are told as they came.
    for vendor in [VendorId::Claude, VendorId::Hermes] {
        let told = told_with(vendor, &format!("42\n\n{LINE}"), grok_output("42"));
        let ended = endings(&told, CALL);
        assert_eq!(ended.len(), 1, "{vendor:?}: {told:?}");
        assert!(ended[0].1.contains(LINE), "{vendor:?}: the line stays in the words: {ended:?}");
    }
}

#[test]
fn the_unified_cursor_agent_is_the_same_program_and_its_card_takes_the_line_out_too() {
    // Mended to the new fact: the unified Cursor Agent is Grok Build, and its own card leaves out the `<subagent_meta>` block of a helper's answer
    // (`result_without_marks`, `src/vendors/cursor.rs`), so the same frames end with the helper's words and nothing under them.
    let told = told_with(VendorId::Cursor, &format!("42\n\n{LINE}"), grok_output("42"));
    assert_eq!(endings(&told, CALL), [(true, "42".to_string())], "{told:?}");
}

#[test]
fn the_numbers_of_the_line_stand_for_the_card_only_where_the_card_has_none_of_its_own() {
    let told = told_with(VendorId::Grok, &format!("42\n\n{LINE}"), grok_output("42"));
    let helpers = roster(&told);
    assert_eq!(helpers.len(), 1, "{helpers:?}");
    let glance = helpers[0].glance.as_ref().expect("the numbers");
    assert_eq!((glance.tool_count, glance.millis), (1, 5239), "from the line, since `rawOutput` has none: {helpers:?}");
    // Where `rawOutput` has its own numbers, they stand.
    let mut raw = grok_output("42");
    raw["tool_calls"] = json!(3);
    raw["duration_ms"] = json!(4000);
    let told = told_with(VendorId::Grok, &format!("42\n\n{LINE}"), raw);
    let glance = roster(&told).first().and_then(|helper| helper.glance.clone()).expect("the numbers");
    assert_eq!((glance.tool_count, glance.millis), (3, 4000), "the numbers that the program gave as numbers: {told:?}");
    // And in a Thread of another agent the line is nobody's bookkeeping, so it gives the roster nothing.
    let told = told_with(VendorId::Cursor, &format!("42\n\n{LINE}"), grok_output("42"));
    let glance = roster(&told).first().and_then(|helper| helper.glance.clone()).expect("a glance of zeros");
    assert_eq!((glance.tool_count, glance.millis), (0, 0), "{told:?}");
}

#[test]
fn a_call_that_is_no_helpers_end_keeps_a_line_like_this_whole() {
    // Hostile: a command whose output ends with the same line is no helper's end.
    let mut talk = at_work(VendorId::Grok);
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "run-1", "title": "echo", "kind": "execute", "rawInput": {"command": "echo"}}));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "run-1", "status": "completed", "kind": "execute",
        "content": [{"type": "content", "content": {"type": "text", "text": format!("hello\n{LINE}")}}],
    }));
    let told = talk.heard();
    let ended = endings(&told, "run-1");
    assert_eq!(ended.len(), 1, "{told:?}");
    assert!(ended[0].1.contains(LINE), "{ended:?}");
}
