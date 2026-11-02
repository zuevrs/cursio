//! What the bridge of omp over rpc does for the settings that a person presses (`fix170_omp_plan_twin_bubble_pinned_card`, b619). omp's own RPC has no
//! switch for its Plan mode: a `prompt` of `/plan` goes to omp's builtin commands first and, because `plan` is a command of omp's screen only, on to the
//! MODEL as the words `/plan`. So the Mode that was pressed ran a model turn that nobody asked for, the chip said Plan and omp was not in plan mode (the
//! session file of 2026-11-01 14:44 has the words and no mode change). The bridge no longer offers the mode, refuses it in words if it is asked, and
//! sends omp's real `set_fast_mode` for the fast switch: nothing that is pressed for a setting is a prompt any more.

use super::*;
use crate::acp::omp_rpc::{OmpRpcBridge, ThinkingLevel, build_config_options};

fn set_config(bridge: &mut OmpRpcBridge, call: u64, config: &str, value: Value) -> (Vec<String>, Vec<Message>) {
    bridge.from_engine(&json!({"jsonrpc": "2.0", "id": call, "method": "session/set_config_option", "params": {"sessionId": "s1", "configId": config, "value": value}}).to_string())
}

/// What `get_state` says of a session of omp whose model has a fast switch.
fn state_with_fast(on: bool) -> Value {
    json!({"sessionId": "omp-1", "model": {"provider": "anthropic", "id": "claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "reasoning": true}, "thinkingLevel": "medium", "fastModeEnabled": on})
}

/// A bridge that knows the fast switch of omp's model, as it is when `get_state` has been answered.
fn bridge_with_fast(on: bool) -> OmpRpcBridge {
    let mut bridge = OmpRpcBridge::new();
    bridge.from_rpc(&json!({"id": "rpc_1", "type": "response", "command": "get_state", "success": true, "data": state_with_fast(on)}).to_string());
    bridge
}

fn id_of(line: &str) -> Value {
    serde_json::from_str::<Value>(line).expect("a line of JSON")["id"].clone()
}

/// The value that `fast` has in the options that an answer carries.
fn fast_in(told: &[Message]) -> Option<Value> {
    told.iter().find_map(|message| match message {
        Message::Response { result: Ok(result), .. } => result["configOptions"].as_array()?.iter().find(|option| option["id"] == "fast").map(|option| option["currentValue"].clone()),
        _ => None,
    })
}

#[test]
fn a_mode_that_is_asked_of_omp_over_rpc_is_refused_in_words_and_omp_is_sent_nothing() {
    for value in ["plan", "default"] {
        let mut bridge = OmpRpcBridge::new();
        let (to_omp, to_window) = set_config(&mut bridge, 30, "mode", json!(value));
        assert!(to_omp.is_empty(), "{value}: omp is sent nothing, least of all a prompt that its model would answer: {to_omp:?}");
        let [Message::Response { id, result: Err(failure) }] = to_window.as_slice() else { panic!("{value}: one refusal is told: {to_window:?}") };
        assert_eq!(id, &json!(30));
        assert!(failure.message.contains("Plan mode") && failure.message.contains("own screen"), "{value}: {failure:?}");
    }
}

#[test]
fn the_fast_switch_is_omps_own_command_and_never_a_prompt() {
    for (value, enabled) in [(json!(true), true), (json!(false), false), (json!("on"), true), (json!("off"), false)] {
        let mut bridge = bridge_with_fast(!enabled);
        let (to_omp, to_window) = set_config(&mut bridge, 31, "fast", value.clone());
        assert_eq!(to_omp.len(), 1, "{value}: {to_omp:?}");
        let sent: Value = serde_json::from_str(&to_omp[0]).unwrap();
        assert_eq!((sent["type"].as_str(), &sent["enabled"]), (Some("set_fast_mode"), &json!(enabled)), "{value}: {sent}");
        assert!(sent.get("message").is_none(), "{value}: no words for omp's model: {sent}");
        assert!(to_window.is_empty(), "{value}: the window waits for omp's answer: {to_window:?}");
    }
}

#[test]
fn omps_answer_to_the_fast_switch_is_what_the_options_say_and_its_refusal_is_told_in_its_words() {
    // Granted: the options say what omp says.
    let mut bridge = bridge_with_fast(false);
    let (to_omp, _) = set_config(&mut bridge, 31, "fast", json!(true));
    let granted = json!({"id": id_of(&to_omp[0]), "type": "response", "command": "set_fast_mode", "success": true, "data": {"enabled": true, "active": true}});
    let (_, told) = bridge.from_rpc(&granted.to_string());
    assert!(matches!(told.as_slice(), [Message::Response { id, result: Ok(_) }] if id == &json!(31)), "{told:?}");
    assert_eq!(fast_in(&told), Some(json!(true)), "{told:?}");
    assert_eq!(bridge.fast_mode, Some(true));
    // Refused (a model with no fast mode): omp's own words, and the switch stays as it was.
    let mut bridge = bridge_with_fast(false);
    let (to_omp, _) = set_config(&mut bridge, 32, "fast", json!(true));
    let refused = json!({"id": id_of(&to_omp[0]), "type": "response", "command": "set_fast_mode", "success": false, "error": "Fast mode is unavailable for the current model."});
    let (_, told) = bridge.from_rpc(&refused.to_string());
    match told.as_slice() {
        [Message::Response { id, result: Err(failure) }] => {
            assert_eq!(id, &json!(32));
            assert_eq!(failure.message, "Fast mode is unavailable for the current model.");
        }
        other => panic!("one refusal in omp's words: {other:?}"),
    }
    assert_eq!(bridge.fast_mode, Some(false), "the switch stays as it was");
}

#[test]
fn the_options_that_omp_over_rpc_tells_have_no_mode_and_no_plan_anywhere() {
    let mut bridge = OmpRpcBridge::new();
    let (to_omp, _) = bridge.from_engine(&json!({"jsonrpc": "2.0", "id": 2, "method": "session/new", "params": {"cwd": "/w", "mcpServers": []}}).to_string());
    let state = to_omp.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).find(|command| command["type"] == "get_state").expect("get_state is asked");
    let (_, told) = bridge.from_rpc(&json!({"id": state["id"], "type": "response", "command": "get_state", "success": true, "data": state_with_fast(false)}).to_string());
    let options = told
        .iter()
        .find_map(|message| match message {
            Message::Response { id, result: Ok(result) } if id == &json!(2) => Some(result["configOptions"].clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the session is answered with its options: {told:?}"));
    let ids: Vec<&str> = options.as_array().unwrap().iter().filter_map(|option| option["id"].as_str()).collect();
    assert_eq!(ids, ["model", "thinking", "fast"], "{options}");
    assert!(!options.to_string().to_lowercase().contains("plan"), "omp over rpc has no Plan mode to offer: {options}");
}

#[test]
fn a_thread_of_omp_over_rpc_that_has_no_mode_sends_nothing_when_one_is_set() {
    let models = vec![json!({"provider": "anthropic", "id": "claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "reasoning": true})];
    let options = build_config_options("anthropic/claude-sonnet-4-5", &models, ThinkingLevel::Medium, &[ThinkingLevel::Off, ThinkingLevel::Low, ThinkingLevel::Medium, ThinkingLevel::High]);
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    up_with(&mut talk, omp_capabilities());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1", "configOptions": options}}));
    talk.heard();
    let before = talk.sent.len();
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
    assert_eq!(talk.sent.len(), before, "a setting that the agent does not have is not asked of it: {:?}", &talk.sent[before..]);
    assert!(!talk.sent_methods().iter().any(|method| method == "session/prompt"));
}

#[test]
fn a_side_of_omp_over_rpc_is_refused_whole_for_it_has_no_mode_and_omp_is_asked_nothing() {
    // A side wants the mode in which the agent only reads. omp over rpc says no mode, so the side ends with the reason before anything is asked of omp:
    // it used to be set by a `/plan` prompt that omp's model answered as words, and the side was not read-only (fix170).
    let options = Options { fork: Some("sess-9".into()), side: Some(("mode".into(), "plan".into())), omp_rpc: true, ..chatty() };
    let mut talk = Talk::new(options);
    up_with(&mut talk, json!({"loadSession": true, "sessionCapabilities": {"fork": {}}}));
    let asked = talk.sent[1]["id"].clone();
    let models = vec![json!({"provider": "anthropic", "id": "claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "reasoning": true})];
    let told_by_omp = build_config_options("anthropic/claude-sonnet-4-5", &models, ThinkingLevel::Medium, &[ThinkingLevel::Off, ThinkingLevel::Low]);
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": "sess-10", "configOptions": told_by_omp}}));
    assert_eq!(talk.exit, Some(1));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("no such setting") && text.contains("only reads"))),
        "{told:?}"
    );
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "nothing was asked of omp, not even the change");
}
