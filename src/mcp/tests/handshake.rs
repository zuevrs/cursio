//! The handshake of `cursio mcp` as a client that does not keep to the protocol's order meets it. The server keeps nothing between two messages (`Server::answer` is a function
//! of the message), so a call that comes before `initialize` is answered like any other, and an `initialize` for a revision that this server does not speak yet is answered with
//! one that it does speak and never refused or left without an answer: the client then says whether it can go on with that one, as the protocol has it.

use serde_json::{Value, json};

use super::{Fake, ask, server_of};
use crate::mcp::VERSIONS;

fn listed(answer: &Value) -> Vec<String> {
    answer["result"]["tools"].as_array().expect("a list of tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

#[test]
fn a_list_of_tools_asked_before_any_handshake_is_answered_and_is_the_list_that_follows_one() {
    let server = server_of(&Fake::saying(""));
    // The very first message of the server's life: no `initialize`, no `initialized`.
    let before = ask(&server, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})).expect("a request is answered");
    assert!(before.get("error").is_none(), "a call before the handshake is not refused: {before}");
    let names = listed(&before);
    assert!(names.iter().any(|name| name == "pane_list"), "the tools are in it: {names:?}");
    // After the handshake it is the same list: the handshake gates nothing.
    let hello = json!({"jsonrpc": "2.0", "id": 2, "method": "initialize", "params": {"protocolVersion": VERSIONS[0], "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}});
    assert!(ask(&server, hello).is_some());
    assert!(ask(&server, json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none(), "a notice is not answered");
    let after = ask(&server, json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"})).expect("answered");
    assert_eq!(listed(&after), names);
}

#[test]
fn a_revision_newer_than_any_spoken_is_answered_with_one_that_is_spoken_and_the_session_goes_on() {
    let server = server_of(&Fake::saying(""));
    let hello = |version: &str| {
        ask(&server, json!({"jsonrpc": "2.0", "id": "h", "method": "initialize", "params": {"protocolVersion": version, "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}))
            .expect("an initialize is answered")
    };
    // Newer than the newest that is spoken, in the shapes a revision has (a date, and a date with a suffix as drafts are named).
    for newer in ["2099-01-01", "9999-12-31", "2100-06-18-draft"] {
        assert!(newer > VERSIONS[0], "{newer} is newer than {}", VERSIONS[0]);
        let said = hello(newer);
        assert!(said.get("error").is_none(), "{newer} is not refused: {said}");
        let version = said["result"]["protocolVersion"].as_str().expect("a version is named");
        assert!(VERSIONS.contains(&version), "{newer} is answered with {version}, which is not spoken");
        assert_ne!(version, newer, "a revision that is not spoken is not claimed");
        // What the client needs to go on is in the answer, as in any other.
        assert_eq!(said["result"]["serverInfo"]["name"], "cursio");
        assert!(said["result"]["capabilities"]["tools"].is_object());
        assert_eq!(said["id"], "h");
        // And the one named is one that is spoken when it is asked for in its turn: the client can go back to it.
        assert_eq!(hello(version)["result"]["protocolVersion"], version);
    }
    // The list follows, as if nothing had been newer.
    let tools = ask(&server, json!({"jsonrpc": "2.0", "id": 9, "method": "tools/list"})).expect("answered");
    assert!(!listed(&tools).is_empty());
}
