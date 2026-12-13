//! The row of a call of one agent to another through Cursio's own server (`agent_start`, `agent_prompt`, `agent_stop`, `agent_list`) is the deed, `Started` `a worker`, and not the two names of a
//! tool and a server that it was (`Ran agent_start in cursio`); the agent it is for is the object's own (`chat_tools::deed_of`, drawn by `rich::deed_el`). Pure: `server_row` is the words and what the
//! object is made of, in either agent's wording of a tool of a server. A call that failed did not do what the deed says, and a tool of another server that has the same name is that server's: both
//! stay the row of a tool of a server, as they were.

use crate::chat::ToolState;
use crate::chat_ui::rich::{ServerRow, server_row};

const ARGS: Option<&str> = Some("name: Ada, prompt: Fix the parser");

fn deed(verb: &'static str, object: &'static str) -> ServerRow {
    ServerRow::Deed { verb, object }
}

fn tool(verb: &'static str, server: &str, name: &str) -> ServerRow {
    ServerRow::Tool { verb, server: server.to_string(), name: name.to_string() }
}

#[test]
fn a_call_to_another_agent_is_the_deed_in_either_agents_wording_and_the_row_of_two_names_where_it_failed() {
    for (name, said_as) in [
        ("agent_start", [("Starting", "a worker"), ("Started", "a worker"), ("Start", "a worker")]),
        ("agent_prompt", [("Telling", "a worker"), ("Told", "a worker"), ("Tell", "a worker")]),
        ("agent_stop", [("Stopping", "a worker"), ("Stopped", "a worker"), ("Stop", "a worker")]),
        ("agent_list", [("Checking", "workers"), ("Checked", "workers"), ("Check", "workers")]),
    ] {
        for title in [format!("mcp__cursio__{name}"), format!("Tool: cursio/{name}")] {
            for (state, (verb, object)) in [ToolState::Running, ToolState::Done, ToolState::Stopped].into_iter().zip(said_as) {
                assert_eq!(server_row(&title, ARGS, state), deed(verb, object), "{title} {state:?}");
            }
            // The words that the call was given make no difference to the row's words, and a call that was given none says the same.
            assert_eq!(server_row(&title, None, ToolState::Done), server_row(&title, ARGS, ToolState::Done), "{title}");
            // A call that failed did not do what the deed says: it is the row of a tool of a server, which says that it was attempted.
            assert_eq!(server_row(&title, ARGS, ToolState::Failed), tool("Run attempted", "cursio", name), "{title}");
        }
    }
}

#[test]
fn the_same_tool_on_another_server_and_another_tool_of_cursios_stay_rows_of_names() {
    for (state, calling) in [(ToolState::Running, "Running"), (ToolState::Done, "Ran")] {
        for name in ["agent_start", "agent_prompt", "agent_stop", "agent_list"] {
            assert_eq!(server_row(&format!("mcp__github__{name}"), ARGS, state), tool(calling, "github", name), "{name} {state:?}");
            assert_eq!(server_row(&format!("Tool: github/{name}"), ARGS, state), tool(calling, "github", name), "{name} {state:?}");
        }
        for name in ["pane_list", "pane_send", "browser_open"] {
            assert_eq!(server_row(&format!("mcp__cursio__{name}"), None, state), tool(calling, "cursio", name), "{name} {state:?}");
        }
    }
}
