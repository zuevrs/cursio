//! `/mcp` for a server that needs a sign-in, in a Thread. Codex's adapter takes only `reconnect` after `/mcp` and answers `/mcp login scratch` with a sentence about its arguments (the real
//! run of 2026-12-05, `Command "/mcp" accepts no arguments, or `reconnect`.`, no model turn); Claude Code's own `/mcp` answered for a server that wants one with its failure
//! (`Dynamic Client Registration rejected (HTTP 401)`). Neither says where the sign-in is, which is the agent's own screen, so the Thread says it in one line when the turn ends and
//! leaves the agent's words as they came. The shapes are those of the recordings; no agent runs here.

use super::*;

const CODEX: &str = "npx -y @agentclientprotocol/codex-acp@2.13.0";
const CLAUDE: &str = "npx -y @agentclientprotocol/claude-agent-acp";

/// The Codex adapter's own sentence for a line it does not take.
const REFUSAL: &str = "Command \"/mcp\" accepts no arguments, or `reconnect`.";

/// What the Thread was told while a turn that began with `first` was answered with `answer` and ended: the messages and the lines, in order.
fn told(program: &str, first: &str, answer: &str) -> (Vec<String>, Vec<String>) {
    let command = program.split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, prompt: Some(first.into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.update(said(answer));
    super::hostile::ends_turn(&mut talk, 3);
    let (mut messages, mut notes) = (Vec::new(), Vec::new());
    for event in talk.heard() {
        match event {
            chat::Event::Said { text, .. } => messages.push(text),
            chat::Event::Note { text, .. } => notes.push(text),
            _ => {}
        }
    }
    (messages, notes)
}

#[test]
fn a_login_that_codex_refuses_is_followed_by_the_line_that_says_where_the_sign_in_is_and_its_sentence_is_left_alone() {
    let (messages, notes) = told(CODEX, "/mcp login scratch", REFUSAL);
    assert_eq!(messages.concat(), REFUSAL, "the adapter's words are shown as they came");
    assert_eq!(notes, ["to sign in to an MCP server, use Codex's own screen: Show Terminal, then /mcp login scratch"]);
}

#[test]
fn a_login_with_no_name_or_a_strange_one_says_the_place_with_a_name_to_fill_in() {
    for typed in ["/mcp login", "/mcp login $(whoami)"] {
        let (_, notes) = told(CODEX, typed, REFUSAL);
        assert_eq!(notes, ["to sign in to an MCP server, use Codex's own screen: Show Terminal, then /mcp login NAME"], "{typed}");
    }
}

#[test]
fn the_other_lines_of_mcp_in_a_codex_thread_say_nothing_more() {
    for (typed, answer) in [
        ("/mcp", "**MCP servers:** 1 (1 connected)\n\n**Connected**\n- `scratch`: 1 tool"),
        ("/mcp reconnect", "Reconnected."),
        ("/mcp reconnect scratch", REFUSAL),
        ("please run /mcp login scratch", REFUSAL),
        ("/mcp login scratch", "Logged in."),
    ] {
        let (_, notes) = told(CODEX, typed, answer);
        assert!(notes.is_empty(), "{typed}: {notes:?}");
    }
}

#[test]
fn claude_says_where_the_sign_in_is_after_an_answer_that_has_a_server_wanting_one_and_not_after_any_other() {
    let wants = "MCP servers: 1 (1 failed)\n\nscratch: Dynamic Client Registration rejected (HTTP 401): {\"error\":\"unauthorized\"}\nRun /mcp reconnect <server> to try again.";
    let (messages, notes) = told(CLAUDE, "/mcp", wants);
    assert_eq!(messages.concat(), wants);
    assert_eq!(notes, ["to sign in to an MCP server, use Claude Code's own screen: Show Terminal, then /mcp"]);
    for answer in ["MCP servers: 1 (1 connected)", "MCP servers: 1 (1 failed)\n\nscratch: spawn npx ENOENT"] {
        assert!(told(CLAUDE, "/mcp", answer).1.is_empty(), "{answer}");
    }
    assert!(told(CLAUDE, "what does 401 mean for a server", wants).1.is_empty(), "words are not the command");
}

#[test]
fn another_agents_thread_is_told_nothing_for_the_same_sentence() {
    assert!(told("/opt/fake/agent --acp", "/mcp login scratch", REFUSAL).1.is_empty());
}
