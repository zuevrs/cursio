//! How a call of Cursio's own tool reaches the window from dsh (build90 q4). dsh's calls carry the name that its model sees, `mcp__cursio__pane_list`
//! (the door itself is called with the plain `pane_list`), and kind `other`: the shape that Claude Code and omp give a tool of any server. The
//! engine must hand such a call to the window as it hands any other, with the title as it came, so that the window's one rule for the calls of a
//! server (`chat_tools::server_of`, the row `Ran` + tool + `in` + server) is what reads it, and dsh has none of its own. That rule is window-only code: its
//! pin is in `chat_ui/tests/server_tool_names.rs`, because the tests of this folder are built for the headless server too. The words of the rows and of the
//! live line are pinned where they are drawn: `chat_ui/tests/row_look.rs` and `chat_ui/tests/server_tool_names.rs`.

use super::tools_door::dsh;
use super::*;

/// What a call that began makes for the window (its title and kind) and what the same call that ended makes (its title and whether it went well).
type Told = (Vec<(String, String)>, Vec<(String, bool)>);

/// The events that a call that began, and one that ended, make for the window, with the title and kind that they carry.
fn call_of(options: Options, title: &str) -> Told {
    call_with(options, title, json!({"limit": 3}))
}

/// The same for a call that was given `input`.
fn call_with(options: Options, title: &str, input: Value) -> Told {
    let mut talk = Talk::new(options);
    talk.up();
    talk.says(chat::Input::Say { text: "look".into(), files: Vec::new() });
    talk.heard();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": title, "kind": "other", "status": "in_progress", "rawInput": input}));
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
    // The same events as a call of a tool of another server from another agent make, with the names put in.
    let (other_began, other_ended) = call_of(Options { name: Some("claude".into()), ..chatty() }, "mcp__github__search_issues");
    assert_eq!(other_began.iter().map(|(_, kind)| kind.as_str()).collect::<Vec<_>>(), ["other"]);
    assert_eq!(other_ended.iter().map(|(_, ok)| *ok).collect::<Vec<_>>(), [true]);
}

/// dsh's shell tool on Windows is `pwsh` (the persistent one too): dsh has no `bash` there, and `pwsh` takes the arguments that `bash` takes (`command`,
/// `description`). Its call is told as the call of `bash` is, a command (`execute`) titled with the command that runs, so that a person reads the command and not
/// the name of the tool, and a Stop knows that a command is running.
#[test]
fn a_call_of_dshs_pwsh_is_a_command_titled_with_it_as_a_call_of_its_bash_is() {
    let input = json!({"command": "Get-ChildItem -Force", "description": "List the files", "timeoutMs": 30000});
    let (bash, _) = call_with(dsh(), "bash", input.clone());
    assert_eq!(bash, [("Get-ChildItem -Force".to_string(), "execute".to_string())], "the call of bash is a command, titled with it");
    let (pwsh, _) = call_with(dsh(), "pwsh", input);
    assert_eq!(pwsh, bash, "the call of pwsh is told as the call of bash is");
}
