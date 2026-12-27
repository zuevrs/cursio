//! What a list of Cursio's tools costs an agent that holds it: how many tools `tools/list` names, how many bytes their JSON takes, how many bytes the `instructions` of `initialize`
//! take, and about how many tokens those are in a request. The budget test (`tests/list_budget.rs`) holds each of these to a line, and the Tools page says the same count to a person
//! (`Cursio adds N tools, about X tokens`, b1413), so the count is made once, here, the way a client is sent the lists: by a server of this crate that runs nothing (`NoRunner`), which
//! has no plugin's tools because those are a person's own and not Cursio's.

use super::*;

/// What the server of one `Options` serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Served {
    /// How many tools `tools/list` names.
    pub tools: usize,
    /// The bytes of the JSON of those tools, as a client is sent them.
    pub list_bytes: usize,
    /// The bytes of the `instructions` that `initialize` sends once for each session.
    pub instructions_bytes: usize,
}

/// How many bytes make a token, for the estimate: the lists are English and JSON, which run at about four bytes to a token, and whatever says the number to a person says `about`.
const BYTES_PER_TOKEN: usize = 4;

pub(crate) fn assistant_tool_names(options: &Options) -> Vec<String> {
    let server = Server::new(options, Box::new(NoRunner)).in_pane(None);
    let mut names: Vec<_> = server.tools().iter().map(|tool| tool.name.to_string()).collect();
    if server.assistant.is_some() {
        names.extend(assistant::NAMES.map(str::to_string));
    }
    names
}

impl Served {
    /// About how many tokens the list and the instructions take in a request: the bytes of both, at `BYTES_PER_TOKEN` to a token.
    pub fn tokens(&self) -> usize {
        (self.list_bytes + self.instructions_bytes) / BYTES_PER_TOKEN
    }
}

/// What the server of `options` serves, built the way `tools/list` and `initialize` build it. A server that cannot answer counts as one that serves nothing (zeros), which the
/// budget test refuses as a list it is not looking at and the Tools page leaves unsaid.
pub fn served_by(options: &Options) -> Served {
    let server = Server::new(options, Box::new(NoRunner)).in_pane(None);
    let list = server.answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), &Cancel::default());
    let tools = list.as_ref().and_then(|answer| answer["result"]["tools"].as_array());
    let hello = server.answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}), &Cancel::default());
    Served {
        tools: tools.map_or(0, Vec::len),
        list_bytes: tools.and_then(|tools| serde_json::to_string(tools).ok()).map_or(0, |text| text.len()),
        instructions_bytes: hello.as_ref().and_then(|answer| answer["result"]["instructions"].as_str()).map_or(0, str::len),
    }
}
