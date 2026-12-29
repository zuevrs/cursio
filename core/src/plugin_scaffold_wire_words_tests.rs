//! What the guides say of the wire between a plugin and the host is what the wire is: a line is a JSON object with an `id`, a `method` and `params`, or a reply with a `result` or an `error`, and no
//! line of either kind carries a `jsonrpc` key (an error's code is a small word, not a number). A guide that calls the wire JSON-RPC 2.0 sends a person who reaches for a library of that protocol
//! to a wire that it does not speak.

use super::*;
use crate::plugin_proto::{RpcFrame, RpcRequest, RpcResponse};

#[test]
fn no_guide_calls_the_wire_json_rpc_2_0_for_a_line_of_it_has_no_jsonrpc_key() {
    let lines = [
        RpcFrame::Request(RpcRequest::call(1, "command", serde_json::json!({ "id": "go" }))).to_line(),
        RpcFrame::Request(RpcRequest::notify("event", serde_json::json!({}))).to_line(),
        RpcFrame::Response(RpcResponse::ok(serde_json::json!(1), serde_json::json!({}))).to_line(),
        RpcFrame::Response(RpcResponse::err(serde_json::json!(1), "refused", "no")).to_line(),
    ];
    for line in &lines {
        assert!(!line.contains("jsonrpc"), "a line of the wire carries a `jsonrpc` key, so the guides may name JSON-RPC 2.0: {line}");
    }
    let mut guides = vec![("the whole guide".to_string(), plugin_authoring_guide_md())];
    guides.extend(Language::ALL.iter().map(|language| (format!("the README of a {language:?} plugin"), plugin_readme_md(*language))));
    for (name, guide) in guides {
        assert!(!guide.contains("JSON-RPC 2.0"), "{name} calls the wire JSON-RPC 2.0, and a line of it has no `jsonrpc` key");
    }
}
