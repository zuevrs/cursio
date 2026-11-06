//! omp 18.16.0's `get_session_stats` has two lists that omp's own `/session` shows and the Session window did not (`build153`, A8): the models that served the
//! answers (`routedModels`: a router or a fallback chain put a model in place of the one that was asked for) and the edits that omp refused, by why
//! (`editRejections`: unseen lines, a stale tag, a parse error ...). Both are left out of the answer when they are empty. The frames were made by the test from
//! omp's own text (its types and the code of its `/session`, read with `strings`, not run); no recorded wire holds one.

use super::*;
use crate::acp::omp_rpc::{OmpRpcBridge, stats_facts_update};
use crate::acp::wire::Message;

/// A `get_session_stats` answer of omp with what `extra` adds to its data.
fn answer(extra: Value) -> String {
    let mut data = json!({
        "sessionId": "s", "userMessages": 2, "assistantMessages": 3, "toolCalls": 4, "toolResults": 4, "totalMessages": 9,
        "tokens": {"input": 100, "output": 50, "cacheRead": 0, "cacheWrite": 0, "total": 150}, "cost": 0.01
    });
    for (key, value) in extra.as_object().expect("an object") {
        data[key] = value.clone();
    }
    json!({"id": "rpc_1", "type": "response", "command": "get_session_stats", "success": true, "data": data}).to_string()
}

/// The updates that the bridge makes of one line of omp's.
fn updates_of(line: &str) -> Vec<Value> {
    let (_, told) = OmpRpcBridge::new().from_rpc(line);
    told.into_iter()
        .map(|message| match message {
            Message::Notice { params, .. } => params["update"].clone(),
            other => panic!("a notice was wanted, not {other:?}"),
        })
        .collect()
}

fn facts_of(updates: &[Value]) -> Vec<Value> {
    updates.iter().filter(|update| update["sessionUpdate"] == "omp_stats_facts").cloned().collect()
}

fn stats_told(told: &[chat::Event]) -> Vec<chat::Event> {
    told.iter().filter(|event| matches!(event, chat::Event::Stats { .. })).cloned().collect()
}

/// A Thread of omp that is up.
fn up() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    talk.up();
    talk.heard();
    talk
}

const SERVED: &str = r#"{"routedModels":{"anthropic/claude-sonnet-4-5":1,"openai/gpt-5":3},"editRejections":{"stale_tag":1,"unseen_lines":2}}"#;

fn the_facts() -> chat::Event {
    chat::Event::Stats {
        served: vec![("openai/gpt-5".into(), 3), ("anthropic/claude-sonnet-4-5".into(), 1)],
        refused: vec![("unseen_lines".into(), 2), ("stale_tag".into(), 1)],
    }
}

#[test]
fn the_stats_answer_tells_the_models_that_served_and_the_edits_refused_most_first() {
    let updates = updates_of(&answer(serde_json::from_str(SERVED).unwrap()));
    assert!(updates.iter().any(|update| update["sessionUpdate"] == "usage_update"), "the usage is told as it was: {updates:?}");
    let facts = facts_of(&updates);
    assert_eq!(facts.len(), 1, "{updates:?}");
    assert_eq!(facts[0]["served"], json!([["openai/gpt-5", 3], ["anthropic/claude-sonnet-4-5", 1]]));
    assert_eq!(facts[0]["refused"], json!([["unseen_lines", 2], ["stale_tag", 1]]), "most first, as omp's own `/session` lists them");
    // The Thread is told them, as one event, and it is no part of the conversation.
    let mut talk = up();
    for update in updates {
        talk.update(update);
    }
    assert_eq!(stats_told(&talk.heard()), [the_facts()]);
}

#[test]
fn an_answer_with_neither_list_says_nothing_of_them() {
    assert!(facts_of(&updates_of(&answer(json!({})))).is_empty());
    // Lists that hold nothing worth a row (a count of none, an empty name) are as good as none.
    assert!(stats_facts_update(&json!({"routedModels": {"": 2, "a": 0}, "editRejections": {}})).is_none());
}

#[test]
fn the_lists_are_bounded_and_a_long_name_is_cut_whole() {
    let many: serde_json::Map<String, Value> = (0..30).map(|n| (format!("model-{n:02}"), json!(1))).collect();
    let update = stats_facts_update(&json!({"routedModels": many})).expect("facts");
    assert_eq!(update["served"].as_array().map(Vec::len), Some(12), "no more rows than a window has a place for");
    let long = "m".repeat(200);
    let update = stats_facts_update(&json!({"editRejections": {long.clone(): 1}})).expect("facts");
    let kind = update["refused"][0][0].as_str().expect("a name");
    assert!(kind.chars().count() <= 60 && long.starts_with(kind.trim_end_matches('\u{2026}')), "{kind}");
}

#[test]
fn the_same_facts_are_told_once_and_a_window_that_comes_later_is_told_them() {
    let mut talk = up();
    let update = facts_of(&updates_of(&answer(serde_json::from_str(SERVED).unwrap()))).remove(0);
    talk.update(update.clone());
    assert_eq!(stats_told(&talk.heard()), [the_facts()]);
    // The answer to the next turn's question says the same: the window is not told again.
    talk.update(update);
    assert!(stats_told(&talk.heard()).is_empty());
    // A window that comes now has them with the rest of what the Thread is.
    talk.says(chat::Input::Resend);
    assert_eq!(stats_told(&talk.heard()), [the_facts()]);
}

#[test]
fn a_session_that_is_gone_to_does_not_keep_the_facts_of_the_one_that_was_left() {
    const FILE: &str = "/home/p/.omp/agent/sessions/--work-project--/2026-10-27T01-00-00_beef.jsonl";
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    up_with(&mut talk, omp_capabilities());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "default")}));
    talk.update(facts_of(&updates_of(&answer(serde_json::from_str(SERVED).unwrap()))).remove(0));
    assert_eq!(stats_told(&talk.heard()), [the_facts()]);
    talk.says(chat::Input::OpenSession { session: FILE.into() });
    let load = talk.sent.last().expect("it asks the agent").clone();
    let mut result = omp_session("openai/gpt-5.2", "high", &["low", "high"], "default");
    result["sessionId"] = json!("beef");
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"].clone(), "result": result}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Reset)), "the window is told the new session from the beginning: {told:?}");
    assert!(stats_told(&told).is_empty(), "what omp said of the session that was left is not the new one's: {told:?}");
}
