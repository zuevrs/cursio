//! What the helper frames of omp's RPC come to in the Thread: the facts of a helper's progress (stage, model, cost, context, how far it says it is,
//! retry), the IRC cards that reach it, and its own words. The frames are HAND-MADE, from the field names of omp's `AgentProgress` and of the
//! `subagent_*` frames of its wire (`rpc-wire.generated.ts`, as read in the study of its Agent Hub); no real omp runs here. The order and the volume
//! of a real helper's frames are for a real run to settle.

use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use crate::acp::wire::Message;

/// The frame that says a helper began: it is known from here on, and a progress frame for an id that never began is ignored.
const BEGAN: &str = r#"{"type":"subagent_lifecycle","payload":{"index":0,"id":"Scout","agent":"explore","agentSource":"bundled","status":"running","description":"Look at the loaders","parentToolCallId":"call-1","sessionFile":"/tmp/helper/scout.jsonl"}}"#;

/// A Thread of omp that is in a turn, and the bridge that talks to it.
fn in_a_turn() -> (Talk, OmpRpcBridge) {
    let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    (talk, OmpRpcBridge::new())
}

/// What the Thread was told by one frame of omp's.
fn tell(talk: &mut Talk, bridge: &mut OmpRpcBridge, line: &str) -> Vec<chat::Event> {
    let (_, told) = bridge.from_rpc(line);
    for message in told {
        match message {
            Message::Notice { params, .. } => talk.update(params["update"].clone()),
            other => panic!("{line}: a notice was wanted, not {other:?}"),
        }
    }
    talk.heard()
}

/// A progress frame of omp's: the record of the helper's progress is its `AgentProgress`.
fn progress(record: Value) -> String {
    json!({"type": "subagent_progress", "payload": {"index": 0, "agent": "explore", "agentSource": "bundled", "task": "Scout", "parentToolCallId": "call-1", "progress": record}}).to_string()
}

/// The helpers as the last roster that the window was told has them.
fn last_roster(told: &[chat::Event]) -> Vec<plan::Subagent> {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Subagents { items } => Some(items.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a roster in {told:?}"))
}

/// What the window is told of the helper's glance, as the wire of the window writes it: the keys that are there.
fn glance_of(told: &[chat::Event]) -> Value {
    serde_json::to_value(&last_roster(told)[0].glance).expect("JSON")
}

#[test]
fn the_counts_of_a_progress_frame_reach_the_window_with_the_helper() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "toolCount": 3, "tokens": 1400, "durationMs": 2500, "currentTool": "grep"})));
    let glance = last_roster(&told)[0].glance.clone().expect("what the helper has done is told");
    assert_eq!((glance.tool_count, glance.tokens, glance.millis, glance.tool.as_deref()), (3, 1400, 2500, Some("grep")));
    // The file of its conversation is the helper's too: a window that comes later asks for the words by it.
    assert_eq!(last_roster(&told)[0].session_file.as_deref(), Some("/tmp/helper/scout.jsonl"));
}

#[test]
fn the_facts_of_a_progress_frame_reach_the_window_with_the_helper() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let told = tell(
        &mut talk,
        &mut bridge,
        &progress(json!({
            "id": "Scout", "status": "running", "toolCount": 3, "tokens": 1400, "durationMs": 2500, "currentTool": "grep",
            "stage": "Reading the loaders", "resolvedModel": "anthropic/claude-sonnet-4-5:high", "cost": 0.0412,
            "contextTokens": 12300, "contextWindow": 200000, "completionPercent": 60,
            "retryState": {"attempt": 2, "maxAttempts": 5, "delayMs": 4000, "errorMessage": "rate limited", "startedAtMs": 1}
        })),
    );
    let glance = glance_of(&told);
    assert_eq!(glance["stage"], "Reading the loaders");
    assert_eq!(glance["model"], "anthropic/claude-sonnet-4-5", "the thinking level that omp adds after a colon is no part of the model's name");
    assert_eq!(glance["cost_micros"], 41_200, "a cost is kept as a whole number of millionths of a dollar");
    assert_eq!(glance["context"], 12_300);
    assert_eq!(glance["percent"], 60);
    assert_eq!(glance["retry"], 2);
}

#[test]
fn the_model_is_the_identity_omp_gives_without_a_level_where_it_gives_one() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    // A model whose own id has a colon in it keeps it: only a level that omp added is cut.
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "resolvedModelIdentity": "ollama/llama3:8b", "resolvedModel": "ollama/llama3:8b:low"})));
    assert_eq!(glance_of(&told)["model"], "ollama/llama3:8b");
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "toolCount": 2, "resolvedModel": "ollama/llama3:8b"})));
    assert_eq!(glance_of(&told)["model"], "ollama/llama3:8b", "with no level named after the colon, the colon is the model's own");
}

#[test]
fn a_frame_that_has_none_of_the_facts_tells_none_and_what_is_no_fact_is_left_out() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "toolCount": 1, "tokens": 10, "durationMs": 100})));
    let glance = glance_of(&told);
    for key in ["stage", "model", "cost_micros", "context", "percent", "retry"] {
        assert!(glance.get(key).is_none(), "a frame that does not say {key} tells none: {glance}");
    }
    // A cost of nothing says nothing, and so does a stage of blanks, a retry that names no attempt, a number that is no number.
    let told = tell(
        &mut talk,
        &mut bridge,
        &progress(json!({
            "id": "Scout", "status": "running", "toolCount": 2, "stage": "  \n ", "resolvedModel": "  ", "cost": 0, "contextTokens": 0,
            "completionPercent": "soon", "retryState": {"maxAttempts": 5}
        })),
    );
    let glance = glance_of(&told);
    for key in ["stage", "model", "cost_micros", "context", "percent", "retry"] {
        assert!(glance.get(key).is_none(), "nothing in the frame is a fact of {key}: {glance}");
    }
    // A cost below zero is none, a percent above a hundred is a hundred, and a stage with control characters in it is one line without them.
    let told = tell(
        &mut talk,
        &mut bridge,
        &progress(json!({"id": "Scout", "status": "running", "toolCount": 3, "cost": -2.5, "completionPercent": 250, "stage": "Reading\u{1b}[2J the\nloaders"})),
    );
    let glance = glance_of(&told);
    assert!(glance.get("cost_micros").is_none(), "{glance}");
    assert_eq!(glance["percent"], 100);
    assert_eq!(glance["stage"], "Reading [2J the loaders");
}

#[test]
fn a_stage_is_cut_whole_at_eighty_letters_and_a_fact_that_is_not_told_again_is_gone() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "toolCount": 1, "stage": "é".repeat(120), "retryState": {"attempt": 1}})));
    let glance = glance_of(&told);
    assert_eq!(glance["stage"].as_str().map(|stage| stage.chars().count()), Some(80), "eighty, the last of them the mark of the cut: {glance}");
    assert_eq!(glance["retry"], 1);
    // omp clears the retry when it is over and the stage when the helper has none: the next record says neither, and the window is told neither.
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "toolCount": 2})));
    let glance = glance_of(&told);
    assert!(glance.get("retry").is_none() && glance.get("stage").is_none(), "{glance}");
}

#[test]
fn the_facts_are_said_in_one_quiet_line_of_short_words_for_the_ones_that_are_there() {
    let glance = |fields: Value| -> plan::Glance {
        let mut record = json!({"tool_count": 3, "tokens": 1400, "millis": 2500});
        record.as_object_mut().expect("an object").extend(fields.as_object().expect("an object").clone());
        serde_json::from_value(record).expect("a glance")
    };
    let all = glance(json!({"stage": "Reading the loaders", "model": "anthropic/claude-sonnet-4-5", "cost_micros": 41_200, "context": 12_000, "percent": 60, "retry": 2}));
    assert_eq!(all.facts_words(false).as_deref(), Some("Reading the loaders \u{b7} claude-sonnet-4-5 \u{b7} $0.04 \u{b7} 12k tokens \u{b7} 60% \u{b7} retry 2"));
    // One that is over has no step it is at, no way to go and no retry it sleeps in: only what was true of the whole of it.
    assert_eq!(all.facts_words(true).as_deref(), Some("claude-sonnet-4-5 \u{b7} $0.04 \u{b7} 12k tokens"));
    // What is not told is not said, and there is no dash for it.
    assert_eq!(glance(json!({"stage": "Reading", "cost_micros": 41_200})).facts_words(false).as_deref(), Some("Reading \u{b7} $0.04"));
    assert_eq!(glance(json!({})).facts_words(false), None, "the counts of its work are no facts of this line");
    // The model is named by its id; a cost that rounds to nothing is under a cent; a context says its size the way the rest of the window does.
    assert_eq!(glance(json!({"model": "openrouter/anthropic/claude-3.5-sonnet"})).facts_words(false).as_deref(), Some("claude-3.5-sonnet"));
    assert_eq!(glance(json!({"cost_micros": 2_000})).facts_words(false).as_deref(), Some("<$0.01"));
    assert_eq!(glance(json!({"cost_micros": 1_234_560})).facts_words(false).as_deref(), Some("$1.23"));
    assert_eq!(glance(json!({"context": 12_300})).facts_words(false).as_deref(), Some("12.3k tokens"));
    assert_eq!(glance(json!({"context": 900})).facts_words(false).as_deref(), Some("900 tokens"));
}
