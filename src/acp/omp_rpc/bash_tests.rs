//! A `!command` of the Thread's is omp's `bash`, and the turn that it holds ends with omp's answer to it. omp answers a command that it was told to end (`abort_bash`, which a Stop of the Thread sends)
//! with `success` and `cancelled: true`, and no exit code: the turn of that command is the one that was stopped, and not one that went well. And an answer that comes for an earlier command, which the
//! turn went on without, is not the answer of the command that holds the turn now. The Stop itself, and the queue behind a turn, are what they were.

use super::*;

/// A bridge whose session is open.
fn open() -> OmpRpcBridge {
    let mut bridge = OmpRpcBridge::new();
    bridge.session_id = "omp-s1".into();
    bridge
}

/// The person says `!command` as the engine's request `call`: the frame that goes to omp for it, and what the Thread is told (the row of the command, running).
fn says(bridge: &mut OmpRpcBridge, call: u64, command: &str) -> Value {
    let words = format!("!{command}");
    let (to_rpc, told) = bridge.from_engine(&request(call, "session/prompt", json!({"sessionId": "omp-s1", "prompt": [{"type": "text", "text": words}]})));
    let frames: Vec<Value> = to_rpc.iter().map(|line| serde_json::from_str(line).expect("a frame")).collect();
    let bash = frames.iter().find(|frame| frame["type"] == "bash").unwrap_or_else(|| panic!("a bash command goes to omp: {to_rpc:?}")).clone();
    assert_eq!(bash["command"], command);
    let rows: Vec<&str> = told.iter().filter_map(|message| status_of(message).map(|(_, status)| status)).collect();
    assert_eq!(rows, ["in_progress"], "the row of the command runs: {told:?}");
    bash
}

/// omp's answer to its `bash` command `frame`.
fn answers(frame: &Value, success: bool, data: Value) -> String {
    json!({"id": frame["id"], "type": "response", "command": "bash", "success": success, "data": data}).to_string()
}

/// The call that a message of the Thread's draws or updates, and the status it gives it.
fn status_of(message: &Message) -> Option<(String, &str)> {
    let Message::Notice { params, .. } = message else { return None };
    let update = &params["update"];
    matches!(update["sessionUpdate"].as_str(), Some("tool_call" | "tool_call_update")).then(|| (update["toolCallId"].as_str().unwrap_or_default().to_string(), update["status"].as_str().unwrap_or_default()))
}

/// How the engine's request `call` was answered in what the Thread was told: the stop reason, or the words of the failure.
fn ended(told: &[Message], call: u64) -> Option<Result<String, String>> {
    told.iter().find_map(|message| match message {
        Message::Response { id, result } if *id == json!(call) => Some(match result {
            Ok(result) => Ok(result["stopReason"].as_str().unwrap_or_default().to_string()),
            Err(failure) => Err(failure.message.clone()),
        }),
        _ => None,
    })
}

/// The statuses that the Thread's calls were given, in order.
fn statuses(told: &[Message]) -> Vec<&str> {
    told.iter().filter_map(|message| status_of(message).map(|(_, status)| status)).collect()
}

#[test]
fn a_command_that_ends_by_itself_is_what_it_always_was() {
    let mut bridge = open();
    let bash = says(&mut bridge, 4, "echo hi");
    let (to_rpc, told) = bridge.from_rpc(&answers(&bash, true, json!({"output": "hi\n", "exitCode": 0, "cancelled": false})));
    assert!(to_rpc.is_empty(), "{to_rpc:?}");
    assert_eq!(statuses(&told), ["completed"]);
    assert_eq!(ended(&told, 4), Some(Ok("end_turn".to_string())), "{told:?}");
    // One that exits with a code says so, and the turn is over as it was.
    let bash = says(&mut bridge, 5, "false");
    let (_, told) = bridge.from_rpc(&answers(&bash, true, json!({"output": "", "exitCode": 1, "cancelled": false})));
    assert_eq!(statuses(&told), ["failed"]);
    assert_eq!(ended(&told, 5), Some(Ok("end_turn".to_string())), "{told:?}");
    // And one that omp refuses is the failure of the turn, in omp's words.
    let bash = says(&mut bridge, 6, "ls");
    let refused = json!({"id": bash["id"], "type": "response", "command": "bash", "success": false, "error": "busy"}).to_string();
    let (_, told) = bridge.from_rpc(&refused);
    assert_eq!(statuses(&told), ["failed"]);
    assert_eq!(ended(&told, 6), Some(Err("busy".to_string())), "{told:?}");
}

#[test]
fn a_command_that_a_stop_ended_is_a_failed_row_and_the_turn_that_was_stopped() {
    let mut bridge = open();
    let bash = says(&mut bridge, 4, "sleep 30");
    // The Stop of the Thread: omp is told to end the run, the command and the try that waits; the bridge answers the cancel and holds the turn for omp's answer to the command.
    let (to_rpc, _) = bridge.from_engine(&notice("session/cancel", json!({"sessionId": "omp-s1"})));
    let kinds: Vec<String> = to_rpc.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter_map(|frame| frame["type"].as_str().map(str::to_string)).collect();
    assert!(kinds.iter().any(|kind| kind == "abort_bash"), "the command is told to end: {kinds:?}");
    // omp answers the command that it ended: `success`, and `cancelled`, with the lines that it had printed and no exit code.
    let (_, told) = bridge.from_rpc(&answers(&bash, true, json!({"output": "one\n", "cancelled": true, "truncated": false})));
    assert_eq!(statuses(&told), ["failed"], "a command that was ended is no command that went well: {told:?}");
    assert_eq!(ended(&told, 4), Some(Ok("cancelled".to_string())), "the turn that the Stop ended is not told as a turn that went well: {told:?}");
}

#[test]
fn the_late_answer_of_an_earlier_command_does_not_end_the_turn_of_the_next() {
    let mut bridge = open();
    let first = says(&mut bridge, 4, "sleep 30");
    // The turn went on without the first command (a Stop that was not waited for to its end, a program that began again): the next command holds the turn now.
    let second = says(&mut bridge, 5, "echo second");
    assert_ne!(first["id"], second["id"]);
    let (to_rpc, told) = bridge.from_rpc(&answers(&first, true, json!({"output": "late\n", "cancelled": true})));
    assert!(to_rpc.is_empty() && told.is_empty(), "an answer for the earlier command tells nothing of the turn that waits: {to_rpc:?} {told:?}");
    // The answer of the command that holds the turn ends it, as it would have.
    let (_, told) = bridge.from_rpc(&answers(&second, true, json!({"output": "second\n", "exitCode": 0, "cancelled": false})));
    assert_eq!(ended(&told, 5), Some(Ok("end_turn".to_string())), "{told:?}");
    assert_eq!(statuses(&told), ["completed"]);
    // And the same answer once more is the answer of nothing.
    let (to_rpc, told) = bridge.from_rpc(&answers(&second, true, json!({"output": "second\n", "exitCode": 0})));
    assert!(to_rpc.is_empty() && told.is_empty(), "{to_rpc:?} {told:?}");
}

#[test]
fn an_answer_that_names_no_command_of_ours_is_the_answer_of_the_one_that_waits_as_it_was() {
    // An omp that does not carry the id back (an old one) is believed for the command that holds the turn, as before.
    let mut bridge = open();
    says(&mut bridge, 4, "echo hi");
    let (_, told) = bridge.from_rpc(r#"{"type":"response","command":"bash","success":true,"data":{"output":"hi\n","exitCode":0}}"#);
    assert_eq!(ended(&told, 4), Some(Ok("end_turn".to_string())), "{told:?}");
}
