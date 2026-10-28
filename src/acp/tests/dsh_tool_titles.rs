//! How a call of Cursio's own tool reaches the window from dsh (build90 q4). dsh's calls carry the name that its model sees, `mcp__cursio__pane_list`
//! (the door itself is called with the plain `pane_list`), and kind `other`: the shape that Claude Code and omp give a tool of any server. The
//! engine must hand such a call to the window as it hands any other, with the title as it came, so that the window's one rule for the calls of a
//! server (`chat_tools::server_of`, the row `Called` + server + tool) is what reads it, and dsh has none of its own. The words of the rows and of the
//! live line are pinned where they are drawn: `chat_ui/tests/row_look.rs` and `chat_ui/tests/server_tool_names.rs`.

use super::tools_door::dsh;
use super::*;

/// What a call that began makes for the window (its title and kind) and what the same call that ended makes (its title and whether it went well).
type Told = (Vec<(String, String)>, Vec<(String, bool)>);

/// The events that a call that began, and one that ended, make for the window, with the title and kind that they carry.
fn call_of(options: Options, title: &str) -> Told {
    let mut talk = Talk::new(options);
    talk.up();
    talk.says(chat::Input::Say { text: "look".into(), files: Vec::new() });
    talk.heard();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": title, "kind": "other", "status": "in_progress", "rawInput": {"limit": 3}}));
    let began: Vec<(String, String)> = talk
        .heard()
        .into_iter()
        .filter_map(|event| match event {
            chat::Event::ToolBegan { title, kind, .. } => Some((title, kind)),
            _ => None,
        })
        .collect();
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "3 panes"}}]}));
    let ended = talk
        .heard()
        .into_iter()
        .filter_map(|event| match event {
            chat::Event::ToolEnded { title, ok, .. } => Some((title, ok)),
            _ => None,
        })
        .collect();
    (began, ended)
}

#[test]
fn a_call_of_cursios_tool_from_dsh_reaches_the_window_with_the_title_the_model_sees_as_any_servers_tool_does() {
    let (began, ended) = call_of(Options { tools: crate::config::ChatTools::None, mcp_servers: Vec::new(), ..dsh() }, "mcp__cursio__pane_list");
    assert_eq!(began, [("mcp__cursio__pane_list".to_string(), "other".to_string())], "the title is not turned into another on the way");
    assert_eq!(ended, [("mcp__cursio__pane_list".to_string(), true)]);
    // The window's one rule for a tool of a server reads it as the server and the tool.
    assert_eq!(crate::chat_tools::server_of(&began[0].0), Some(("cursio".to_string(), "pane_list".to_string())));
    // The same events as a call of a tool of another server from another agent make, with the names put in.
    let (other_began, other_ended) = call_of(Options { name: Some("claude".into()), ..chatty() }, "mcp__github__search_issues");
    assert_eq!(other_began.iter().map(|(_, kind)| kind.as_str()).collect::<Vec<_>>(), ["other"]);
    assert_eq!(other_ended.iter().map(|(_, ok)| *ok).collect::<Vec<_>>(), [true]);
}
