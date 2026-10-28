//! What a REAL client does at the door, as it was seen (build90, the orchestrator's check of dsh, `dsh-mcp-client 0.0.1`, which is the MCP
//! TypeScript SDK's streamable-HTTP client): the headers it sends, the order of its requests, and the one answer of the door that it goes on
//! after. No real agent is run here: this is its traffic, written down.
//!
//! The order is `POST initialize` (protocol 2025-11-25), `POST notifications/initialized`, then `GET /mcp` with the key, to open the stream that
//! a server may speak on by itself, and then `POST tools/list`. The door answers that GET `405` with `Allow: POST`, which the client's own rules
//! read as "this server has no stream" and go on. So the `405` is the door's answer on purpose and must never become an event stream.

use serde_json::{Value, json};

use super::kit::{door, post, raw, request, usual};
use crate::mcp_http::Wish;

fn wish() -> Wish {
    Wish { args: vec!["--panes".to_string()], pane: None, asker: None }
}

/// The headers dsh puts on a request, besides the name and the key: no `Origin` (it is no browser) and no `Mcp-Session-Id` (the door gives none).
fn dsh_headers(door: &crate::mcp_http::Door, accept: &str) -> Vec<(String, String)> {
    let mut headers = usual(door);
    for (name, value) in [
        ("Accept", accept),
        ("Accept-Encoding", "gzip, deflate"),
        ("Accept-Language", "*"),
        ("MCP-Protocol-Version", "2025-11-25"),
        ("Sec-Fetch-Mode", "cors"),
        ("User-Agent", "node"),
    ] {
        headers.push((name.to_string(), value.to_string()));
    }
    headers
}

#[test]
fn what_dsh_sends_is_taken_in_the_order_it_sends_it_and_the_405_of_its_get_is_not_the_end_of_it() {
    let Some((door, _)) = door(wish()) else { return };
    let post_headers = dsh_headers(&door, "application/json, text/event-stream");
    let say = |body: Value, headers: &[(String, String)]| raw(&door, &request("POST", "/mcp", headers, &body.to_string()));

    // 1. initialize: one JSON answer, with who the server is and what it has, and no session to keep.
    let initialize = say(
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "dsh-mcp-client", "version": "0.0.1"}}}),
        &post_headers,
    );
    assert_eq!(initialize.status, 200, "{initialize:?}");
    assert!(initialize.header("content-type").is_some_and(|kind| kind.starts_with("application/json")), "{initialize:?}");
    assert!(initialize.header("mcp-session-id").is_none(), "the door keeps no session, so it gives no id of one: {initialize:?}");
    let said = initialize.json();
    assert_eq!(said["id"], 0);
    assert_eq!(said["result"]["serverInfo"]["name"], "cursio");
    assert!(said["result"]["capabilities"]["tools"].is_object(), "{said}");
    assert!(said["result"]["protocolVersion"].as_str().is_some_and(|version| !version.is_empty()), "{said}");

    // 2. the notice that it is up: accepted, with nothing to say.
    let up = say(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}), &post_headers);
    assert_eq!((up.status, up.body.as_str()), (202, ""), "{up:?}");

    // 3. the GET that asks for a stream that the server could speak on by itself: refused, in the one way that the client goes on after.
    let get_headers = dsh_headers(&door, "text/event-stream");
    let stream = raw(&door, &request("GET", "/mcp", &get_headers, ""));
    assert_eq!(stream.status, 405, "{stream:?}");
    assert_eq!(stream.header("allow"), Some("POST"), "{stream:?}");
    assert!(stream.header("content-type").is_none_or(|kind| !kind.contains("event-stream")), "never a stream: {stream:?}");
    assert!(stream.body.is_empty(), "{stream:?}");

    // 4. and the tools are listed after it, on a door that was not harmed by the refusal.
    let list = say(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), &post_headers);
    assert_eq!(list.status, 200, "{list:?}");
    let tools = list.json();
    let names: Vec<&str> = tools["result"]["tools"].as_array().expect("a list").iter().filter_map(|tool| tool["name"].as_str()).collect();
    assert!(names.contains(&"pane_list"), "{names:?}");
}

#[test]
fn a_get_with_the_key_is_405_with_allow_post_whatever_it_accepts_and_the_door_never_opens_a_stream() {
    let Some((door, _)) = door(wish()) else { return };
    for accept in ["text/event-stream", "application/json, text/event-stream", "*/*"] {
        let said = raw(&door, &request("GET", "/mcp", &dsh_headers(&door, accept), ""));
        assert_eq!(said.status, 405, "{accept}: {said:?}");
        assert_eq!(said.header("allow"), Some("POST"), "{accept}: {said:?}");
        assert!(said.header("content-type").is_none_or(|kind| !kind.contains("event-stream")), "{accept}: {said:?}");
        // The answer ends the connection: a stream that is held open would never be read to its end.
        assert!(said.body.is_empty(), "{accept}: {said:?}");
    }
    // The refusal is no harm to the door: a call after it is taken as before.
    let said = post(&door, &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    assert_eq!(said.status, 200, "{said:?}");
}

#[test]
fn a_get_without_the_key_is_401_and_says_what_it_wants_and_not_405_that_would_say_the_path_is_there() {
    let Some((door, _)) = door(wish()) else { return };
    // The name is right and the key is not given: the first of the three questions is the one that is answered, and nothing else is told.
    let without: Vec<(String, String)> = dsh_headers(&door, "text/event-stream").into_iter().filter(|(name, _)| name != "Authorization").collect();
    let said = raw(&door, &request("GET", "/mcp", &without, ""));
    assert_eq!(said.status, 401, "{said:?}");
    assert_eq!(said.header("www-authenticate"), Some("Bearer"), "{said:?}");
    assert!(said.header("allow").is_none(), "a door that is not let in says nothing of what it takes: {said:?}");
    // A wrong key is the same.
    let mut wrong = without.clone();
    wrong.push(("Authorization".to_string(), format!("Bearer {}", "0".repeat(64))));
    let said = raw(&door, &request("GET", "/mcp", &wrong, ""));
    assert_eq!(said.status, 401, "{said:?}");
    assert!(said.header("allow").is_none(), "{said:?}");
}
