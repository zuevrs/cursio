//! The permission that Cursor Agent asks before it calls Cursio's own question tool: its title is the server and the tool as one name of a wire
//! (`cursio: ask_user_question`), and the card said just that, two names that nobody reads. The card now says what the tool is, in plain words, and the
//! person is still asked (a name alone is no proof that the server is Cursio's, so nothing is answered for them).

use crate::chat::{Ask, AskKind};
use crate::chat_tools::is_own_question_tool;
use crate::chat_ui::ask_card::{permission_question, skipped_permission_command};

/// How agents word the name of that tool: Claude Code and omp, Codex, and Cursor Agent's one name for the server and the tool.
const OWN: [&str; 8] = [
    "cursio: ask_user_question",
    "cursio-ask_user_question",
    "cursio.ask_user_question",
    "cursio/ask_user_question",
    "Tool: cursio/ask_user_question",
    "mcp__cursio__ask_user_question",
    "MCP: cursio: ask_user_question",
    "  cursio: ask_user_question?  ",
];

#[test]
fn the_ways_that_agents_word_the_name_of_cursios_question_tool_are_known_and_no_other_name_is() {
    for title in OWN {
        assert!(is_own_question_tool(title), "{title:?} names Cursio's question tool");
    }
    for title in [
        "",
        "ask_user_question",
        "cursio",
        "cursio: pane_list",
        "mcp__cursio__pane_list",
        "other: ask_user_question",
        "mcp__github__ask_user_question",
        "cursio2: ask_user_question",
        "cursio: ask_user_question_twice",
        "xcursio-ask_user_question",
        "Run cursio: ask_user_question",
    ] {
        assert!(!is_own_question_tool(title), "{title:?} is no name of Cursio's question tool");
    }
}

#[test]
fn the_card_that_asks_before_the_tool_is_called_does_not_say_the_two_names_of_a_wire() {
    for title in OWN {
        let question = permission_question("other", title, None);
        assert!(
            !question.is_empty() && question.ends_with('?') && !question.contains("ask_user_question") && !question.contains("cursio:"),
            "{title:?} is asked as {question:?}"
        );
    }
}

#[test]
fn a_permission_that_is_no_name_of_a_tool_of_a_server_in_a_spelling_that_the_row_reads_is_asked_as_it_always_was() {
    // The title `mcp__github__search_issues` was in this list: the card says the tool and the server now, as the row of the call does (`the_permission_of_a_tool_of_a_server_*`
    // below). A title that is one name of a server and a tool in a spelling that the row does not read is not told apart from any other words, and is left as the agent wrote it.
    for title in ["github: search_issues", "cursio: pane_list", "Read src/main.rs"] {
        assert_eq!(permission_question("other", title, None), format!("{title}?"), "{title:?}");
    }
}

#[test]
fn the_permission_of_a_tool_of_a_server_names_the_tool_and_the_server_as_the_row_of_the_call_does() {
    // Claude Code, omp, Gemini CLI, Grok, Droid, Hermes Agent and Antigravity reach the card as `mcp__server__tool` (`vendors::reword`), Codex as `Tool: server/tool`.
    for (title, server, tool) in [
        ("mcp__github__search_issues", "github", "search_issues"),
        ("mcp__cursio__pane_list", "cursio", "pane_list"),
        ("Tool: github/get_issue", "github", "get_issue"),
        ("mcp__github__search_issues?", "github", "search_issues"),
    ] {
        let question = permission_question("other", title, None);
        assert!(
            question.ends_with('?') && question.contains(tool) && question.contains(server) && !question.contains("mcp__") && !question.contains("Tool:"),
            "{title:?} is asked as {question:?}"
        );
        // The line that is left of a call that was refused says the same two names.
        let ask = Ask { id: 1, what: AskKind::Permission, title: title.to_string(), details: Vec::new(), offers: Vec::new(), shape: crate::chat::Shape::default(), answer: None };
        let left = skipped_permission_command(&ask);
        assert!(left.contains(tool) && left.contains(server) && !left.contains("mcp__") && !left.contains("Tool:"), "{title:?} is left as {left:?}");
    }
}
