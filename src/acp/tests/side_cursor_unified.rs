//! A side of Cursor Agent on the unified program (`--side mode=ask`, no `--fork`: its `sessionCapabilities` are `list`, `resume` and `close`, so the side is a session of its own that is new, and the
//! window tells it a brief of the Thread). What its `session/new` holds (recorded on 2026-12-04, program 2.0.9, the 56 models cut to two) is the older `modes` list with `default`, `plan` and `ask`
//! and NO option `mode` (its options are the model, the reasoning effort and the speed), so the side asks for `ask` the older way, `session/set_mode`, once, and nothing is said to the agent until it
//! has taken it; the chat ends where it does not take it or lists no such mode. What the recording does not hold is the program's own answer to `session/set_mode`: the result here is the schema's empty one.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

fn side_of_cursor() -> Options {
    Options { side: Some(("mode".into(), "ask".into())), ..thread_of(VendorId::Cursor) }
}

/// What the program says of itself in `initialize`: it loads, lists, resumes and closes sessions, and says nothing of forking one.
fn capabilities() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"list": {}, "resume": {}, "close": {}}})
}

/// What the program answers to `session/new`: the older `modes`, the models, and three options of which none is a `mode`.
fn start() -> Value {
    json!({
        "sessionId": "cursor-u1",
        "modes": {
            "currentModeId": "default",
            "availableModes": [{"id": "default", "name": "Agent"}, {"id": "plan", "name": "Plan"}, {"id": "ask", "name": "Ask"}]
        },
        "models": {
            "currentModelId": "grok-4.7",
            "availableModels": [
                {"modelId": "default", "name": "Auto", "_meta": {"totalContextTokens": 256_000}},
                {"modelId": "grok-4.7", "name": "Grok 4.7", "_meta": {"totalContextTokens": 256_000}}
            ]
        },
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "grok-4.7",
             "options": [{"value": "default", "name": "Auto"}, {"value": "grok-4.7", "name": "Grok 4.7"}]},
            {"id": "reasoning_effort", "name": "Reasoning Effort", "category": "thought_level", "type": "select", "currentValue": "high",
             "options": [{"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"}, {"value": "high", "name": "High"}, {"value": "xhigh", "name": "Extra High"}]},
            {"id": "fast", "name": "Speed", "type": "select", "currentValue": "false",
             "options": [{"value": "false", "name": "Standard"}, {"value": "true", "name": "Fast"}]}
        ]
    })
}

/// A side whose agent has made its new session out of `start`; the change of the mode is the last thing that was sent.
fn begun(start: Value) -> Talk {
    let mut talk = Talk::new(side_of_cursor());
    up_with(&mut talk, capabilities());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "no fork and no going back: a session of its own");
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": start}));
    talk
}

fn bad(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.clone()), _ => None }).collect()
}

#[test]
fn a_side_of_the_unified_cursor_agent_asks_for_ask_the_older_way_and_the_brief_waits_for_it() {
    let mut talk = begun(start());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/set_mode"], "its start holds no option `mode`, only the older `modes`");
    assert_eq!(talk.sent[2]["params"], json!({"sessionId": "cursor-u1", "modeId": "ask"}));
    let told = talk.heard();
    assert!(bad(&told).is_empty(), "{told:?}");
    // The window sends the brief the moment the side says it is ready: it is held, and the agent is told nothing of it while it is in the mode that edits.
    talk.says(chat::Input::Say { text: "What does main do?".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), Vec::<String>::new(), "nothing is said to Cursor Agent while it is in the mode that edits");
    let change = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": change, "result": {}}));
    assert_eq!(prompts_sent(&talk), ["What does main do?"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "cursor-u1");
    assert_eq!(talk.exit, None);
}

#[test]
fn a_unified_cursor_agent_that_refuses_ask_ends_the_side_and_the_brief_is_never_said_to_it() {
    let mut talk = begun(start());
    talk.heard();
    talk.says(chat::Input::Say { text: "What does main do?".into(), files: vec![] });
    let change = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": change, "error": {"code": -32602, "message": "Invalid mode: ask"}}));
    assert_eq!(talk.exit, Some(1));
    assert!(bad(&talk.heard()).iter().any(|words| words.contains("did not take `ask`") && words.contains("only reads")));
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()), "a side that could edit was told what to do: {:?}", talk.sent_methods());
}

#[test]
fn a_unified_start_that_lists_no_ask_ends_the_side_before_it_is_asked_anything() {
    let mut said = start();
    said["modes"]["availableModes"].as_array_mut().expect("the modes").retain(|mode| mode["id"] != "ask");
    let mut talk = begun(said);
    assert_eq!(talk.exit, Some(1));
    assert!(bad(&talk.heard()).iter().any(|words| words.contains("and not `ask` for its `mode`")), "{:?}", talk.screen);
    assert!(!talk.sent_methods().contains(&"session/set_mode".to_string()), "no change is asked for a mode that the agent does not list");
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()));
}
