//! The bridge's side of going to another session in a Thread that is up (`switch_session`, o3 of `build66_omp_overlays`): what it asks of omp, and what it
//! does when omp cannot open the file, so that the Thread that stays is told the session it is in and none of what the other one said.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::acp::omp_rpc::OmpRpcBridge;

#[cfg(unix)]
fn engine_says(bridge: &mut OmpRpcBridge, value: Value) -> (Vec<String>, Vec<Message>) {
    bridge.from_engine(&value.to_string())
}

#[cfg(unix)]
fn load(bridge: &mut OmpRpcBridge, id: u64, file: &str) -> Vec<String> {
    engine_says(bridge, json!({"jsonrpc": "2.0", "id": id, "method": "session/load", "params": {"sessionId": file, "cwd": "/w", "mcpServers": []}})).0
}

/// The `type` of each command that went to omp.
#[cfg(unix)]
fn types(lines: &[String]) -> Vec<String> {
    lines.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter_map(|value| value["type"].as_str().map(str::to_string)).collect()
}

/// A bridge that is in the session `id`, as `get_state` says it.
#[cfg(unix)]
fn in_session(id: &str) -> OmpRpcBridge {
    let mut bridge = OmpRpcBridge::new();
    bridge.from_rpc(&json!({"id": "rpc_1", "type": "response", "command": "get_state", "success": true, "data": {"sessionId": id}}).to_string());
    bridge
}

#[cfg(unix)]
const OLD: &str = "/h/.omp/agent/sessions/--w--/old.jsonl";

#[cfg(unix)]
#[test]
fn another_session_is_asked_for_by_its_file_and_then_its_messages_and_its_state() {
    let mut bridge = in_session("old-id");
    let sent = load(&mut bridge, 7, OLD);
    let asked = types(&sent);
    let at = |name: &str| asked.iter().position(|kind| kind == name).unwrap_or_else(|| panic!("{name} in {asked:?}"));
    assert!(at("switch_session") < at("get_messages") && at("get_messages") < at("get_state"), "{asked:?}");
    let switch: Value = serde_json::from_str(&sent[at("switch_session")]).unwrap();
    assert_eq!(switch["sessionPath"], OLD);
}

#[cfg(unix)]
#[test]
fn a_file_that_omp_will_not_open_is_answered_with_its_words_and_leaves_the_session_as_it_was() {
    let mut bridge = in_session("old-id");
    load(&mut bridge, 7, OLD);
    let (_, told) = bridge.from_rpc(r#"{"id":"rpc_2","type":"response","command":"switch_session","success":false,"error":"no such file"}"#);
    assert_eq!(told.len(), 1, "{told:?}");
    match &told[0] {
        Message::Response { id, result: Err(failure) } => {
            assert_eq!(id, &json!(7));
            assert!(failure.message.contains("no such file"), "{failure:?}");
        }
        other => panic!("an answer that says why: {other:?}"),
    }
    // The messages that follow are the Thread that stays, not the file that was asked for: they are not told as the session's.
    let (_, told) = bridge.from_rpc(
        r#"{"id":"rpc_3","type":"response","command":"get_messages","success":true,"data":{"messages":[{"role":"user","content":"an old question"}]}}"#,
    );
    assert!(told.is_empty(), "{told:?}");
    let (_, told) = bridge.from_rpc(r#"{"id":"rpc_4","type":"response","command":"get_state","success":true,"data":{"sessionId":"old-id","sessionName":"Old"}}"#);
    assert!(
        told.iter().all(|message| match message {
            Message::Notice { params, .. } => params["sessionId"] == "old-id",
            _ => false,
        }),
        "what is told after is told of the session that it is in: {told:?}"
    );
    // The same session is asked for again: the bridge knows it is in it, and does not switch.
    let again = types(&load(&mut bridge, 8, "old-id"));
    assert!(!again.iter().any(|kind| kind == "switch_session"), "{again:?}");
}

#[cfg(unix)]
#[test]
fn a_switch_that_omp_cancels_is_a_failure_too() {
    let mut bridge = in_session("old-id");
    load(&mut bridge, 7, OLD);
    let (_, told) = bridge.from_rpc(r#"{"id":"rpc_2","type":"response","command":"switch_session","success":true,"data":{"cancelled":true}}"#);
    assert!(matches!(told.as_slice(), [Message::Response { result: Err(_), .. }]), "{told:?}");
    let again = types(&load(&mut bridge, 8, "old-id"));
    assert!(!again.iter().any(|kind| kind == "switch_session"), "the session id went back: {again:?}");
}

#[cfg(unix)]
#[test]
fn a_switch_that_works_tells_the_messages_of_the_session_and_answers_the_load_with_its_id() {
    let mut bridge = in_session("old-id");
    load(&mut bridge, 7, OLD);
    let (_, told) = bridge.from_rpc(r#"{"id":"rpc_2","type":"response","command":"switch_session","success":true,"data":{"cancelled":false}}"#);
    assert!(told.is_empty(), "{told:?}");
    let (_, told) = bridge.from_rpc(
        r#"{"id":"rpc_3","type":"response","command":"get_messages","success":true,"data":{"messages":[{"role":"user","content":"a question"},{"role":"assistant","content":"an answer"}]}}"#,
    );
    assert_eq!(told.len(), 2, "{told:?}");
    let (_, told) = bridge.from_rpc(r#"{"id":"rpc_4","type":"response","command":"get_state","success":true,"data":{"sessionId":"new-id"}}"#);
    assert!(
        told.iter().any(|message| matches!(message, Message::Response { id, result: Ok(result) } if id == &json!(7) && result["sessionId"] == "new-id")),
        "{told:?}"
    );
}
