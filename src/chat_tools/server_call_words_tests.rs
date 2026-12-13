//! The words of a call of a tool of a server, as Cursor's line says them (`Ran search_issues in github`): the verb of a command, the tool first and the server after it. The row of the Thread
//! (`chat_ui::rich::server_row`, held by `chat_ui/tests/question_row.rs`) and the live line (`step_words`) both take the verb and the joint from `server_call_verb` and `server_call_joint`, so a
//! call is worded the same in both and cannot drift: it said `Called github search_issues` before, the server first.

use super::*;

fn call(title: &str, state: ToolState) -> Tool {
    Tool {
        id: "1-call".into(),
        title: title.into(),
        kind: "other".into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    }
}

#[test]
fn a_call_of_a_tool_of_a_server_has_the_verb_of_a_command_while_it_goes_when_it_ended_and_when_it_was_stopped() {
    assert_eq!(server_call_verb(ToolState::Running), "Running");
    assert_eq!(server_call_verb(ToolState::Done), "Ran");
    // Mended to the new fact: a call that did not come to anything says `Run attempted`, as Cursor says it, and not `Ran`, which says it ran (a command that failed did run, and keeps `Ran`).
    assert_eq!(server_call_verb(ToolState::Failed), "Run attempted");
    // Mended to the new fact: a call that was stopped says so, as a command does, and not with the plain `Run` of a call that never began.
    assert_eq!(server_call_verb(ToolState::Stopped), "Stopped");
    for state in [ToolState::Running, ToolState::Done, ToolState::Stopped] {
        assert_eq!(server_call_verb(state), command_verb(state), "{state:?}: a call of a server's tool is worded as a command is");
    }
    assert_eq!(server_call_joint(), "in");
}

#[test]
fn the_live_line_says_the_tool_first_and_the_server_after_it_in_either_agents_wording() {
    // Claude Code, omp and dsh word the title `mcp__server__tool`, Codex `Tool: server/tool`.
    for title in ["mcp__github__search_issues", "Tool: github/search_issues"] {
        assert_eq!(step_words(&call(title, ToolState::Running)).as_deref(), Some("Running search_issues in github"), "{title}");
    }
    // The tool's own name keeps the rest of the wire name (`mcp__fs__read__file` is the tool `read__file` of the server `fs`).
    assert_eq!(step_words(&call("mcp__fs__read__file", ToolState::Running)).as_deref(), Some("Running read__file in fs"));
}

#[test]
fn the_live_line_has_no_words_for_a_call_that_is_over_and_cursios_own_tools_keep_theirs() {
    for state in [ToolState::Done, ToolState::Failed, ToolState::Stopped] {
        assert_eq!(step_words(&call("mcp__github__search_issues", state)), None, "{state:?}");
    }
    let ask = format!("mcp__{}__{}", crate::mcp_setup::NAME, crate::mcp::ask::NAME);
    assert_eq!(step_words(&call(&ask, ToolState::Running)).as_deref(), Some("Asking questions"));
}
