//! The row of ONE call of Cursio's `pane_list`, as five real agents worded it and as each card says it (b5380): the words that the agent sent make no row of a tool of a server in the window
//! (`Calling` and the agent's own words, a hash and an underscore name), and the title that the card makes of them is the row that every agent's tool of a server has, `Ran pane_list in cursio`.
//! Pure words, no window: `vendors::reword_tests` pins what each card says, `acp::trace_tests` the replay of each whole wire.

use crate::chat::ToolState;
use crate::chat_ui::rich::{ServerRow, server_row};
use crate::vendors::{CallWords, VendorId};
use serde_json::json;

/// What each of the five agents sent for the call, with the frame's `_meta` and `rawInput` where the card reads them: Droid 1.25.0, Hermes Agent 0.23.2, Antigravity 1.5.14, Gemini CLI 0.68.0, Grok 1.0.89.
fn real_calls() -> Vec<(VendorId, &'static str, Option<serde_json::Value>, Option<serde_json::Value>)> {
    vec![
        (VendorId::Droid, "cursio: Pane list", Some(json!({"factory": {"source": "mcp", "server": "cursio", "tool": "pane_list"}})), Some(json!({}))),
        (VendorId::Hermes, "mcp__editor_cursio_86ff2559__pane_list", None, None),
        (VendorId::Antigravity, "Run mcp_cursio_pane_list", None, Some(json!({"toolSummary": "Pane list check"}))),
        (VendorId::Gemini, "pane_list (cursio MCP Server)", None, None),
        (VendorId::Grok, "use_tool", None, Some(json!({"tool_input": {}, "tool_name": "cursio__pane_list"}))),
    ]
}

#[test]
fn what_each_agent_sent_is_no_row_of_a_tool_of_a_server_but_what_its_card_says_is() {
    for (id, title, meta, input) in real_calls() {
        // What the agent sent: not a row that names the server and the tool as the person knows them. Hermes' is read as a tool of a server whose name is the agent's bookkeeping.
        let before = server_row(title, None, ToolState::Done);
        assert!(!matches!(&before, ServerRow::Tool { server, name, .. } if server == "cursio" && name == "pane_list"), "{id:?}: {title:?} is read as {before:?}");
        // What the card makes of it, at work and gone: the verb says the call, the two names are the server's and the tool's own.
        let call = CallWords { title, kind: "other", meta: meta.as_ref(), input: input.as_ref(), places: None };
        let said = id.spec().acp_quirks.reword_call(&call).unwrap_or_else(|| panic!("{id:?} says nothing of {title:?}"));
        for state in [ToolState::Running, ToolState::Done, ToolState::Failed] {
            match server_row(&said.title, None, state) {
                ServerRow::Tool { server, name, .. } => assert_eq!((server.as_str(), name.as_str()), ("cursio", "pane_list"), "{id:?} {state:?}"),
                other => panic!("{id:?} {state:?}: {other:?}"),
            }
        }
    }
}
