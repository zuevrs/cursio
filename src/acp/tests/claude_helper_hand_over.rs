//! The end of a helper's card in a Claude Code Thread. The adapter words the end of the card for the model that started the helper: a foreground helper hands its report back by a call of its own
//! (`SubagentHandback`, a step of the helper) and its card ends with "This agent's report was delivered to you as a message from ... Read it there; it is not repeated here.", and a helper that goes on in the background
//! ends its card at once with "Async agent launched successfully. (This tool result is internal metadata ...", the helper's id and what the model is to do (the study X7, with 0.113.0). A person reads neither: the first
//! card ends with the report itself, where the helper's call carried it, and the second with nothing. The shapes are the adapter's, as the engine is told them; no agent runs here.

use super::*;

/// What a foreground helper's card ends with, as the adapter words it.
const DELIVERED: &str = "This agent's report was delivered to you as a message from \"a56d65e499381d347\" (its SubagentHandback call). Read it there; it is not repeated here.";

/// What a background helper's card ends with, at its launch.
const LAUNCHED: &str = "Async agent launched successfully. (This tool result is internal metadata - never quote or paste any part of it, including the agentId below, into a user-facing message.)\nagentId: a31af2ded0c1 (internal ID - do not mention to user)\nThe agent is working in the background. You will be notified automatically when it completes.";

fn started() -> Talk {
    let command = "npx -y @agentclientprotocol/claude-agent-acp".split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, ..chatty() });
    talk.up();
    talk.says(chat::Input::Say { text: "count the files in src".into(), files: Vec::new() });
    talk.heard();
    talk
}

/// The call that begins a helper.
fn task(id: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": id, "title": "Task", "kind": "other", "status": "in_progress",
        "rawInput": {"description": "Count files in src", "prompt": "Count the files in src", "subagent_type": "general-purpose"},
        "_meta": {"claudeCode": {"toolName": "Task"}},
    })
}

/// The helper's own call that hands its report back, as a step of the helper: its input is the report.
fn hand_back(id: &str, parent: &str, report: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": id, "title": "SubagentHandback", "kind": "other", "status": "in_progress",
        "rawInput": {"message": report},
        "_meta": {"claudeCode": {"toolName": "SubagentHandback", "parentToolUseId": parent}},
    })
}

fn ends(id: &str, words: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": words}}],
        "_meta": {"claudeCode": {"toolName": "Task"}},
    })
}

/// What a card ended with, as the lines of its output, once told; none for a card that did not end in these events.
fn output_of(told: &[chat::Event], card: &str) -> Option<Vec<String>> {
    told.iter().find_map(|event| match event {
        chat::Event::ToolEnded { id, details, .. } if id == card => Some(
            details
                .iter()
                .filter_map(|detail| match detail {
                    crate::chat::Detail::Output(line) => Some(line.clone()),
                    _ => None,
                })
                .collect(),
        ),
        _ => None,
    })
}

#[test]
fn a_foreground_helper_s_card_ends_with_the_report_the_helper_handed_back_and_not_with_the_sentence_for_the_model() {
    let mut talk = started();
    talk.update(task("toolu_task"));
    talk.update(hand_back("toolu_hand", "toolu_task", "Four files in src: a.py, b.py, c.py and d.py."));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "toolu_hand", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "{\"success\":true,\"message\":\"Report delivered to your caller.\"}"}}],
        "_meta": {"claudeCode": {"toolName": "SubagentHandback", "parentToolUseId": "toolu_task"}},
    }));
    talk.update(ends("toolu_task", DELIVERED));
    let told = talk.heard();
    assert_eq!(output_of(&told, "toolu_task"), Some(vec!["Four files in src: a.py, b.py, c.py and d.py.".to_string()]), "the card says what the helper concluded: {told:?}");
    assert!(output_of(&told, "toolu_hand").is_some(), "the helper's own call is a row as it was");
}

#[test]
fn each_helper_s_card_has_its_own_report_and_a_helper_that_handed_back_nothing_has_no_sentence_either() {
    let mut talk = started();
    talk.update(task("toolu_one"));
    talk.update(task("toolu_two"));
    talk.update(hand_back("hand_two", "toolu_two", "Second report."));
    talk.update(hand_back("hand_one", "toolu_one", "First report."));
    talk.update(ends("toolu_one", DELIVERED));
    talk.update(ends("toolu_two", DELIVERED));
    talk.update(task("toolu_three"));
    talk.update(ends("toolu_three", DELIVERED));
    let told = talk.heard();
    assert_eq!(output_of(&told, "toolu_one"), Some(vec!["First report.".to_string()]));
    assert_eq!(output_of(&told, "toolu_two"), Some(vec!["Second report.".to_string()]));
    assert_eq!(output_of(&told, "toolu_three"), Some(Vec::new()), "no report came: the card says nothing, and not the model's sentence");
}

#[test]
fn a_background_helper_s_card_ends_with_nothing_of_the_words_for_the_model_and_not_its_internal_id() {
    let mut talk = started();
    talk.update(task("toolu_bg"));
    talk.update(ends("toolu_bg", LAUNCHED));
    let told = talk.heard();
    let output = output_of(&told, "toolu_bg").expect("the card ends at the launch");
    assert!(output.is_empty(), "nothing of the launch words is shown: {output:?}");
    assert!(!format!("{told:?}").contains("a31af2ded0c1"), "the helper's internal id is on no row: {told:?}");
}

#[test]
fn a_card_whose_end_is_in_the_helper_s_own_words_keeps_them() {
    let mut talk = started();
    talk.update(task("toolu_plain"));
    talk.update(hand_back("hand_plain", "toolu_plain", "A report that the card does not use."));
    talk.update(ends("toolu_plain", "There are four files in src."));
    let told = talk.heard();
    assert_eq!(output_of(&told, "toolu_plain"), Some(vec!["There are four files in src.".to_string()]), "only the model's hand-over words are put right");
}
