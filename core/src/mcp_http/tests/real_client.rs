//! What a REAL client does at the door, as it was seen (build90, a real check of dsh, `dsh-mcp-client 0.0.1`, which is the MCP
//! TypeScript SDK's streamable-HTTP client): the headers it sends, the order of its requests, and the one answer of the door that it goes on
//! after. No real agent is run here: this is its traffic, written down.
//!
//! The order is `POST initialize` (protocol 2025-11-25), `POST notifications/initialized`, then `GET /mcp` with the key, to open the stream that
//! a server may speak on by itself, and then `POST tools/list`. The door used to answer that GET `405` with `Allow: POST`, which the client's own
//! rules read as "this server has no stream" and go on; it now opens the stream (`200`, `text/event-stream`), the one way that it can tell a client
//! that its list of tools changed when a window was lent or taken back, and the `405` stays for a GET that does not ask for one. What the client
//! does after the GET goes on as it did: the stream holds up nothing.

use serde_json::{Value, json};

use super::kit::{door, post, raw, request, stream_with, usual};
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

// MENDED TO THE NEW FACT: the GET of the client was answered 405 on purpose and was never to become an event stream. It is now answered with the stream, so that a client that was lent a window after it
// began is told that its list changed; what the client does after it is what this test has always pinned.
#[test]
fn what_dsh_sends_is_taken_in_the_order_it_sends_it_and_the_stream_that_its_get_opens_holds_up_nothing() {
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

    // 3. the GET that asks for a stream that the server speaks on by itself: opened, with no length (it ends when the connection does), and kept open.
    let get_headers = dsh_headers(&door, "text/event-stream");
    let stream = stream_with(&door, &get_headers);
    assert_eq!(stream.status, 200, "{:?}", stream.headers);
    assert_eq!(stream.header("content-type"), Some("text/event-stream"), "{:?}", stream.headers);
    assert!(stream.header("content-length").is_none(), "{:?}", stream.headers);

    // 4. and the tools are listed after it, on a connection of its own while the stream is open: nothing was held up.
    let list = say(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), &post_headers);
    assert_eq!(list.status, 200, "{list:?}");
    let tools = list.json();
    let names: Vec<&str> = tools["result"]["tools"].as_array().expect("a list").iter().filter_map(|tool| tool["name"].as_str()).collect();
    assert!(names.contains(&"pane_list"), "{names:?}");
}

// MENDED TO THE NEW FACT: the door answered every GET with the key 405 and `Allow: POST`, whatever it accepted. A GET that lists `text/event-stream` among what it accepts now opens the stream; every
// other GET is still 405, and says what the door takes now (`Allow: GET, POST`).
#[test]
fn a_get_with_the_key_opens_the_stream_only_when_it_asks_for_one_and_any_other_is_405_with_what_the_door_takes() {
    let Some((door, _)) = door(wish()) else { return };
    let mut open = Vec::new();
    for accept in ["text/event-stream", "application/json, text/event-stream", "TEXT/EVENT-STREAM;q=0.5"] {
        let stream = stream_with(&door, &dsh_headers(&door, accept));
        assert_eq!(stream.status, 200, "{accept}: {:?}", stream.headers);
        assert_eq!(stream.header("content-type"), Some("text/event-stream"), "{accept}: {:?}", stream.headers);
        open.push(stream);
    }
    // What does not ask for one: a program that takes anything (a `curl` is not to wait on a stream), a type that is no stream, a stream that is said to be unwanted, and a page.
    for accept in ["*/*", "application/json", "text/event-stream;q=0", "text/html"] {
        let said = stream_with(&door, &dsh_headers(&door, accept));
        assert_eq!(said.status, 405, "{accept}: {:?}", said.headers);
        assert_eq!(said.header("allow"), Some("GET, POST"), "{accept}: {:?}", said.headers);
        assert!(said.header("content-type").is_none_or(|kind| !kind.contains("event-stream")), "{accept}: {:?}", said.headers);
    }
    // The streams that are open and the refusals are no harm to the door: a call after them is taken as before.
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
