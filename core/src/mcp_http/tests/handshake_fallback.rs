//! The door has no list of revisions and no fallback of its own: an `initialize` goes to `mcp::Server::answer`, so a revision that this server does not speak is answered here with the NEWEST that it speaks,
//! as `cursio mcp` answers it (`mcp/tests/handshake_fallback.rs`), and one that is spoken is answered as it was asked.

use serde_json::json;

use super::kit::{door, rpc};
use crate::mcp::VERSIONS;
use crate::mcp_http::Wish;

#[test]
fn the_door_answers_a_revision_that_is_not_spoken_with_the_newest_that_is_and_one_that_is_spoken_as_asked() {
    let Some((door, _)) = door(Wish { args: vec!["--panes".to_string()], pane: None, asker: None }) else { return };
    let hello = |version: &str| rpc(&door, "initialize", json!({"protocolVersion": version, "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}));
    for asked in ["2099-01-01", "2024-01-01"] {
        let said = hello(asked);
        assert!(said.get("error").is_none(), "{asked}: {said}");
        assert_eq!(said["result"]["protocolVersion"], VERSIONS[0], "{asked}: the newest that is spoken");
    }
    assert_eq!(hello("2025-06-18")["result"]["protocolVersion"], "2025-06-18", "a revision that is spoken is answered as it was asked");
}
