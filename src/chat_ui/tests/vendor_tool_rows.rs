//! The row of ONE call of Cursio's `pane_list`, as five real agents worded it and as each card says it (b5380): the words that the agent sent make no row of a tool of a server in the window
//! (`Calling` and the agent's own words, a hash and an underscore name), and the title that the card makes of them is the row that every agent's tool of a server has, `Ran pane_list in cursio`.
//! Pure words, no window: `vendors::reword_tests` pins what each card says, `acp::trace_tests` the replay of each whole wire. The last test is of Cursio's own question tool, which Hermes Agent is given
//! at the address of its Thread: the row of that call is the row of a question, as for every agent that is given the tool.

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

#[test]
fn hermes_agents_call_of_cursios_question_tool_is_the_row_of_a_question_and_no_other_call_of_its_is() {
    // Hermes Agent calls a server that a client sent `editor_NAME_` and eight hexadecimal digits (SEEN on 0.23.2 for `pane_list`: `mcp__editor_cursio_86ff2559__pane_list`), and the question tool
    // is called so too: `mcp__editor_cursio_<hash>__ask_user_question`.
    let title = "mcp__editor_cursio_86ff2559__ask_user_question";
    let reworded = |title: &str| {
        let call = CallWords { title, kind: "other", meta: None, input: None, places: None };
        VendorId::Hermes.spec().acp_quirks.reword_call(&call).map(|said| said.title)
    };
    // As it comes it is a tool of a server whose name is the agent's bookkeeping, and no question: the row would have said `Ran ask_user_question in editor_cursio_86ff2559`.
    assert!(matches!(server_row(title, None, ToolState::Done), ServerRow::Tool { ref server, .. } if server == "editor_cursio_86ff2559"), "{title}");
    // As its card says it, the row is the one that every agent's question has: `Asking you` while the card of the question stands, `Asked you` after it, whatever ended the call.
    let said = reworded(title).expect("the card says the call of the tool of Cursio's server that a client sent");
    assert_eq!(said, "mcp__cursio__ask_user_question");
    assert_eq!(server_row(&said, Some("questions: [1]"), ToolState::Running), ServerRow::Question { verb: "Asking", names: "cursio ask_user_question questions: [1]".to_string() });
    for state in [ToolState::Done, ToolState::Failed, ToolState::Stopped] {
        assert_eq!(server_row(&said, None, state), ServerRow::Question { verb: "Asked", names: "cursio ask_user_question".to_string() }, "{state:?}");
    }
    // The same name on another server of the person's, and another tool of Cursio's, are not the question: they are said with the names that were sent.
    assert_eq!(reworded("mcp__editor_github_86ff2559__ask_user_question").as_deref(), Some("mcp__github__ask_user_question"));
    assert!(matches!(server_row("mcp__github__ask_user_question", None, ToolState::Done), ServerRow::Tool { .. }));
    assert_eq!(reworded("mcp__editor_cursio_86ff2559__pane_list").as_deref(), Some("mcp__cursio__pane_list"));
    // A server of Hermes' own list with the name of Cursio's has no `editor_` and no hash: it is left as it came, and so is a hash that is not eight hexadecimal digits.
    assert_eq!(reworded("mcp__cursio__ask_user_question"), None);
    assert_eq!(reworded("mcp__editor_cursio_86ff255__ask_user_question"), None);
}
