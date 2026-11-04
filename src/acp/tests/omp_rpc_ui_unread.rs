//! A question that omp waits for and that the bridge cannot read (fix187 t3, backlog b772): the line is no frame that the bridge knows (a method that a
//! later omp adds, a list that is none), so it reaches the Thread as a line of noise and nothing answers it, and omp holds the turn for ever. The
//! program that reads omp's output asks `cancel_for_unread_dialog` for each line that the bridge did not read, and writes what it gives: the cancelling
//! of that request by its id, which omp reads as the person's no and goes on (`wire/frames.ts`: `CancelUiResponse`; an id that omp does not hold is
//! ignored, so a line that asked for no answer is harmless to answer).

use super::*;
use crate::acp::omp_rpc::{cancel_for_unread_dialog, parse_stdout_frame};

/// One `extension_ui_request` with the fields that its method has, its `id` made of the method's name.
fn ui(method: &str, fields: Value) -> String {
    let mut frame = json!({"type": "extension_ui_request", "id": format!("ui-{method}"), "method": method});
    for (key, value) in fields.as_object().expect("fields are an object") {
        frame[key] = value.clone();
    }
    frame.to_string()
}

#[test]
fn a_request_that_the_bridge_cannot_read_is_cancelled_by_its_id_and_a_frame_that_asks_for_nothing_is_not_answered() {
    for (what, line) in [
        ("a method that a later omp adds", ui("setFooter", json!({"lines": ["a"]}))),
        ("an ask whose questions are no list", ui("ask", json!({"questions": "which?"}))),
        ("a select whose options are no list", ui("select", json!({"title": "Pick", "options": 5}))),
        ("a confirm with no title", ui("confirm", json!({"message": "m"}))),
    ] {
        assert!(parse_stdout_frame(&line).is_none(), "{what}: the bridge does not read it");
        let reply = cancel_for_unread_dialog(&line).unwrap_or_else(|| panic!("{what}: it is answered"));
        let sent: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!((sent["type"].as_str(), sent["cancelled"].clone()), (Some("extension_ui_response"), json!(true)), "{what}");
        assert_eq!(sent["id"], serde_json::from_str::<Value>(&line).unwrap()["id"], "{what}: by the id of the request");
    }
    for (what, line) in [
        ("a command's response", json!({"type": "response", "id": "x", "command": "get_state", "success": true}).to_string()),
        ("an event", json!({"type": "message_update", "id": "x"}).to_string()),
        ("a request with no id", json!({"type": "extension_ui_request", "method": "ask"}).to_string()),
        ("a request whose id is no text", json!({"type": "extension_ui_request", "id": 7, "method": "ask"}).to_string()),
        ("a request whose id is empty", json!({"type": "extension_ui_request", "id": "", "method": "ask"}).to_string()),
        ("a line that is no JSON", "not json".to_string()),
        ("a line that is not an object", "[1,2]".to_string()),
    ] {
        assert_eq!(cancel_for_unread_dialog(&line), None, "{what}");
    }
}
