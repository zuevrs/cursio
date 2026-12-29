//! s5 of `fix135_strict_stand_ins`, the door's side: what the door says to a client is held against the same table as what `cursio mcp` says
//! (`mcp::spec_table`). The door gives the answers that the stdio server gives (`serve.rs`), so what is new here is only the transport's own
//! word: a POST that is answered with one JSON message says `Content-Type: application/json`.

use serde_json::json;

use super::kit::{door, post};
use crate::mcp::spec_table::answer_faults;
use crate::mcp_http::Wish;

#[test]
fn what_the_door_answers_to_the_calls_of_a_client_fits_the_protocol() {
    let wish = Wish { args: vec!["--all".to_string()], pane: None, asker: None };
    let Some((door, _)) = door(wish) else { return };
    let calls = [
        ("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}})),
        ("tools/list", json!({})),
        ("tools/call", json!({"name": "pane_list", "arguments": {}})),
        ("tools/call", json!({"name": "no_such_tool", "arguments": {}})),
        ("ping", json!({})),
    ];
    for (at, (method, params)) in calls.into_iter().enumerate() {
        let id = json!(at + 1);
        let said = post(&door, &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        assert_eq!(said.status, 200, "{method}: {said:?}");
        let kind = said.header("content-type").unwrap_or_default();
        assert!(kind.starts_with("application/json"), "{method}: the answer is one JSON message and says so, not {kind:?}");
        let found = answer_faults(method, &id, &said.json());
        assert!(found.is_empty(), "{method}: {found:#?}");
    }
}
