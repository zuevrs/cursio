//! The words of the row of a call of a tool of a server (`fix193` t3, b799). Cursio's own question tool put a card in front of the person and, above it, a row
//! that read `Calling cursio ask_user_question questions: [1]`: the names of a server and a tool and a count. The row says what the call IS now, `Asking you`
//! while the card stands and `Asked you` after it, and the names and the count are the first line of what it opens to. Only Cursio's own tool (the tool
//! `mcp::ask::NAME` on the server `mcp_setup::NAME`) is read so: the same name on another server, and any other tool of Cursio's, stay rows of names. Pure:
//! `server_row` is the words and what the object is made of, and `window_tests/question_row.rs` pins what the window draws for each.

use crate::chat::ToolState;
use crate::chat_ui::rich::{ServerRow, server_row};

const ARGS: Option<&str> = Some("questions: [1]");

fn question(verb: &'static str, names: &str) -> ServerRow {
    ServerRow::Question { verb, names: names.to_string() }
}

fn tool(verb: &'static str, server: &str, name: &str) -> ServerRow {
    ServerRow::Tool { verb, server: server.to_string(), name: name.to_string() }
}

#[test]
fn cursios_question_says_asking_you_while_the_card_stands_and_asked_you_after_it_in_either_agents_title() {
    // Codex words a tool of a server `Tool: server/tool`; Claude Code, omp and dsh `mcp__server__tool`.
    for title in ["Tool: cursio/ask_user_question", "mcp__cursio__ask_user_question"] {
        assert_eq!(server_row(title, ARGS, ToolState::Running), question("Asking", "cursio ask_user_question questions: [1]"), "{title} at work");
        // Whatever ended it: the answer, a refusal, a call that went wrong, the person's stop. The row says it was asked.
        for state in [ToolState::Done, ToolState::Failed, ToolState::Stopped] {
            assert_eq!(server_row(title, ARGS, state), question("Asked", "cursio ask_user_question questions: [1]"), "{title} {state:?}");
        }
    }
}

#[test]
fn the_names_and_the_count_are_the_first_line_of_the_opened_row_and_a_call_given_no_words_has_the_names_alone() {
    let ours = "Tool: cursio/ask_user_question";
    assert_eq!(server_row(ours, None, ToolState::Done), question("Asked", "cursio ask_user_question"));
    // No words at all, and spaces only, are the same.
    assert_eq!(server_row(ours, Some(""), ToolState::Done), question("Asked", "cursio ask_user_question"));
    assert_eq!(server_row(ours, Some("   "), ToolState::Done), question("Asked", "cursio ask_user_question"));
    // The padding of words goes; the words stay as the agent gave them.
    assert_eq!(server_row(ours, Some("  questions: [2]  "), ToolState::Done), question("Asked", "cursio ask_user_question questions: [2]"));
}

#[test]
fn a_tool_of_that_name_on_another_server_and_another_tool_of_cursios_stay_rows_of_names() {
    // The verb of a tool of a server is the one of a command (Cursor's `Ran search_issues in github`, `chat_tools::server_call_verb`); a title that names no server keeps `Calling` and `Called`.
    // A call that was stopped says `Stopped`, as a command does (mended to the new fact); one that failed says `Run attempted` and not `Ran` (mended to the new fact).
    for (state, calling) in [(ToolState::Running, "Running"), (ToolState::Done, "Ran"), (ToolState::Failed, "Run attempted"), (ToolState::Stopped, "Stopped")] {
        // The same name on another server is that server's tool, in either wording.
        assert_eq!(server_row("Tool: github/ask_user_question", ARGS, state), tool(calling, "github", "ask_user_question"), "{state:?}");
        assert_eq!(server_row("mcp__github__ask_user_question", ARGS, state), tool(calling, "github", "ask_user_question"), "{state:?}");
        // Another tool of Cursio's own is a call of a tool of a server, as any is.
        assert_eq!(server_row("Tool: cursio/pane_list", Some("limit: 3"), state), tool(calling, "cursio", "pane_list"), "{state:?}");
        assert_eq!(server_row("mcp__cursio__pane_list", None, state), tool(calling, "cursio", "pane_list"), "{state:?}");
    }
}

#[test]
fn a_name_that_only_begins_like_cursios_question_or_differs_in_its_case_is_not_it() {
    let state = ToolState::Done;
    // A server whose name begins with `cursio`, a tool whose name begins with the question's, the same words in other letters, and the server's name
    // run into the tool's: each is a name of its own.
    assert_eq!(server_row("Tool: cursio2/ask_user_question", ARGS, state), tool("Ran", "cursio2", "ask_user_question"));
    assert_eq!(server_row("Tool: cursio-dev/ask_user_question", ARGS, state), tool("Ran", "cursio-dev", "ask_user_question"));
    assert_eq!(server_row("Tool: cursio/ask_user_question_all", ARGS, state), tool("Ran", "cursio", "ask_user_question_all"));
    assert_eq!(server_row("Tool: cursio/ask_user", ARGS, state), tool("Ran", "cursio", "ask_user"));
    assert_eq!(server_row("Tool: Cursio/ask_user_question", ARGS, state), tool("Ran", "Cursio", "ask_user_question"));
    assert_eq!(server_row("Tool: cursio/Ask_User_Question", ARGS, state), tool("Ran", "cursio", "Ask_User_Question"));
    assert_eq!(server_row("mcp__cursio_ask_user_question", ARGS, state), ServerRow::Title { verb: "Called" });
}

#[test]
fn a_title_that_names_no_server_is_a_row_of_its_title_as_it_was() {
    for (state, calling) in [(ToolState::Running, "Calling"), (ToolState::Done, "Called"), (ToolState::Failed, "Call attempted")] {
        // The bare name of the tool is no server's tool: the row of it has no server to say.
        assert_eq!(server_row("ask_user_question", ARGS, state), ServerRow::Title { verb: calling });
        assert_eq!(server_row("Ask the person", None, state), ServerRow::Title { verb: calling });
        assert_eq!(server_row("", None, state), ServerRow::Title { verb: calling });
    }
}

#[test]
fn the_names_of_the_two_come_from_the_tool_and_the_door_and_not_from_this_file() {
    // The row reads the tool's name and the door's server from the code that makes them; if either is renamed, this says it before a picture does.
    assert_eq!(crate::mcp::ask::NAME, "ask_user_question");
    assert_eq!(crate::mcp_setup::NAME, "cursio");
    let title = format!("Tool: {}/{}", crate::mcp_setup::NAME, crate::mcp::ask::NAME);
    assert!(matches!(server_row(&title, None, ToolState::Running), ServerRow::Question { .. }), "{title}");
}
