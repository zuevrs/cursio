//! What omp's windows over the Thread ask of the agent (`build72_omp_windows_2`): the model window reads the models again when it opens and when a
//! sign-in ended; the tree window asks for the tree of the session and is told its turns, the way the Thread finds them again.

use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;

fn omp_thread() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    up_with(&mut talk, omp_capabilities());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "default")}));
    talk.heard();
    talk
}

/// The `type` of each command that went to omp.
fn types(lines: &[String]) -> Vec<String> {
    lines.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter_map(|value| value["type"].as_str().map(str::to_string)).collect()
}

fn answer(command: &str, success: bool, data: Value) -> String {
    json!({"id": "rpc_9", "type": "response", "command": command, "success": success, "data": data}).to_string()
}

#[test]
fn a_window_of_models_that_opens_has_omp_asked_for_its_models_again() {
    let mut talk = omp_thread();
    let before = talk.sent.len();
    talk.says(chat::Input::ReadModels);
    let asked = talk.sent.last().expect("the engine tells omp's bridge");
    assert_eq!(talk.sent.len(), before + 1);
    assert_eq!(asked["method"], "omp/models");
}

#[test]
fn an_agent_that_is_not_omp_has_nothing_to_read_again() {
    let mut plain = Talk::new(chatty());
    plain.up();
    plain.heard();
    let before = plain.sent.len();
    plain.says(chat::Input::ReadModels);
    assert_eq!(plain.sent.len(), before, "{:?}", plain.sent.last());
    assert!(plain.heard().is_empty(), "the window is told nothing either");
}

#[test]
fn the_bridge_reads_the_models_again_when_the_engine_asks() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_engine(&json!({"jsonrpc": "2.0", "method": "omp/models", "params": {}}).to_string());
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(types(&sent), vec!["get_available_models"]);
}

#[test]
fn the_models_are_read_again_when_omp_says_a_sign_in_or_a_sign_out_ended() {
    for command in ["login", "logout"] {
        let mut bridge = OmpRpcBridge::new();
        let (sent, _) = bridge.from_rpc(&answer(command, true, json!({"providerId": "anthropic"})));
        assert_eq!(types(&sent), vec!["get_available_models"], "after {command}");
    }
}

#[test]
fn a_sign_in_that_failed_changes_no_list() {
    let mut bridge = OmpRpcBridge::new();
    let failed = json!({"id": "rpc_9", "type": "response", "command": "login", "success": false, "error": "cancelled"}).to_string();
    let (sent, told) = bridge.from_rpc(&failed);
    assert!(types(&sent).is_empty(), "{sent:?}");
    assert!(told.is_empty(), "{told:?}");
}

#[test]
fn the_list_that_comes_back_replaces_the_facts_the_window_has() {
    let mut bridge = OmpRpcBridge::new();
    let models = |ids: &[&str]| json!({"models": ids.iter().map(|id| json!({"provider": "anthropic", "id": id, "name": id})).collect::<Vec<_>>()});
    let facts_of = |told: &[Message]| -> Vec<usize> {
        told.iter()
            .filter_map(|message| match message {
                Message::Notice { params, .. } => params.get("update").filter(|update| update["sessionUpdate"] == "omp_model_facts").and_then(|update| update["models"].as_array().map(Vec::len)),
                _ => None,
            })
            .collect()
    };
    let (_, first) = bridge.from_rpc(&answer("get_available_models", true, models(&["a", "b"])));
    let (_, again) = bridge.from_rpc(&answer("get_available_models", true, models(&["a", "b", "c"])));
    assert_eq!(facts_of(&first), vec![2]);
    assert_eq!(facts_of(&again), vec![3], "the second reading is the whole list, not what was added to the first");
}
