//! The handshake as a client that does not keep to the protocol's order meets it at the door: the door keeps nothing between two requests (every POST is one message, answered as
//! the stdio server answers it), so a list of tools asked before any `initialize` is answered with the tools, and an `initialize` for a revision newer than any spoken is answered
//! with one that is spoken. What `cursio mcp` says for the same messages is in `mcp/tests/handshake.rs`; here it is the door's own transport that is held to it.

use serde_json::{Value, json};

use super::kit::{door, post, rpc};
use crate::mcp_http::Wish;

fn names(answer: &Value) -> Vec<String> {
    answer["result"]["tools"].as_array().expect("a list of tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

fn wish() -> Wish {
    Wish { args: vec!["--panes".to_string()], pane: None, asker: None }
}

#[test]
fn a_list_of_tools_that_is_the_first_request_of_a_door_is_answered_with_the_tools() {
    let Some((door, _)) = door(wish()) else { return };
    // The first request that this door ever hears is not an `initialize`.
    let said = post(&door, &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    assert_eq!(said.status, 200, "{said:?}");
    let before = said.json();
    assert!(before.get("error").is_none(), "{before}");
    let tools = names(&before);
    assert!(tools.iter().any(|name| name == "pane_list"), "{tools:?}");
    // After a handshake it is the same list.
    let hello = rpc(&door, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}));
    assert!(hello.get("error").is_none(), "{hello}");
    assert_eq!(names(&rpc(&door, "tools/list", json!({}))), tools);
}

#[test]
fn an_initialize_for_a_revision_newer_than_any_spoken_is_answered_with_one_that_is_spoken() {
    let Some((door, _)) = door(wish()) else { return };
    let hello = |version: &str| rpc(&door, "initialize", json!({"protocolVersion": version, "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}));
    let said = hello("2099-01-01");
    assert!(said.get("error").is_none(), "{said}");
    let version = said["result"]["protocolVersion"].as_str().expect("a version is named").to_string();
    assert_ne!(version, "2099-01-01", "a revision that is not spoken is not claimed");
    // What it names is a revision that is spoken: asked for in its turn, the door says it back (the list of revisions is `mcp::VERSIONS`, and the door has no list of its own).
    assert_eq!(hello(&version)["result"]["protocolVersion"], version.as_str(), "{said}");
    assert_eq!(said["result"]["serverInfo"]["name"], "cursio");
    assert!(said["result"]["capabilities"]["tools"].is_object());
    // The door goes on: the list is there.
    assert!(!names(&rpc(&door, "tools/list", json!({}))).is_empty());
}
