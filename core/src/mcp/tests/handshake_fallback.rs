//! The revision that `initialize` answers with when the client asks for one that this server does not speak: the NEWEST one that it speaks (the protocol's own rule for it: another version that the server
//! supports, which SHOULD be the latest), and not an older one picked by habit. A revision that is spoken is answered as it was asked, and so is each of the four. What `cursio mcp` and the door say for
//! the same messages is the same function's (`Server::initialize`), so the door's test (`mcp_http/tests/handshake_fallback.rs`) is the same row.

use serde_json::{Value, json};

use super::{Fake, ask, server_of};
use crate::mcp::VERSIONS;

#[test]
fn a_revision_that_is_not_spoken_is_answered_with_the_newest_that_is() {
    let server = server_of(&Fake::saying(""));
    let hello = |version: Value| {
        ask(&server, json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": version, "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}))
            .expect("an initialize is answered")
    };
    // Newer than any spoken, older than any spoken, a date that never was a revision, and no date at all.
    for asked in [json!("2099-01-01"), json!("2024-01-01"), json!("1999-01-01"), json!("2100-06-18-draft"), json!(""), Value::Null, json!(1), json!(["2025-06-18"])] {
        let said = hello(asked.clone());
        assert!(said.get("error").is_none(), "{asked} is not refused: {said}");
        assert_eq!(said["result"]["protocolVersion"], VERSIONS[0], "{asked}: the newest that is spoken");
    }
}

#[test]
fn a_revision_that_is_spoken_is_answered_as_it_was_asked_and_is_not_taken_for_the_newest() {
    let server = server_of(&Fake::saying(""));
    for version in VERSIONS {
        let said = ask(&server, json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": version, "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}))
            .expect("an initialize is answered");
        assert_eq!(said["result"]["protocolVersion"], *version);
    }
    assert!(VERSIONS.len() > 1, "the rows above tell the newest from the others");
}
