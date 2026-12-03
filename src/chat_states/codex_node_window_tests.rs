//! A Thread of Codex on a computer with no Node.js (`pack_adapter_first_start_offline_1203`, row 5; b1550: a bare `npx` ended with 127 on a PC that has none). Codex goes through the same
//! npm adapter as Claude Code, so it meets the same missing launcher: its Thread says that it is Node.js that was not found, in the words of the first screen, and is never a bare exit
//! code; and a Thread that cannot go on has a way out of its tab, whichever agent it is with.

use super::ended::{Ended, Why};
use super::window_tests::{room_of, spots};
use crate::welcome::plan;
use gpui_kit::TestAppContext;

/// What a restart starts a Thread of Codex with, as the pane keeps it.
const CODEX: &str = "\"$CURSIO_BIN\" acp --name \"Codex\" --resume sess-2 -- npx -y @agentclientprotocol/codex-acp";

#[gpui_kit::test]
fn the_thread_of_codex_whose_npx_is_not_there_says_that_node_js_was_not_found_and_has_a_way_out_of_its_tab(cx: &mut TestAppContext) {
    // The pane's program never said a word, and its shell says 127: the command was not found.
    let room = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.started_as(CODEX);
            terminal.command_over(Some(127), cx);
        });
    });
    cx.update(|cx| {
        assert_eq!(room.terminal.read(cx).ended(), Some(Ended { code: Some(127), why: Why::NotInstalled }));
        assert_eq!(room.states.read(cx).line(cx), format!("ended: {}", plan::node_words(&["Codex"])), "Node.js is what is said, not the agent and not the code");
    });
    let seen = spots(cx, room.handle);
    let names: Vec<&str> = seen.keys().map(String::as_str).collect();
    assert!(names.iter().any(|name| name.ends_with("-close") && (name.starts_with("chat-state-") || name.starts_with("chat-ended-"))), "the tab has a way out of it: {names:?}");
}

/// What a restart starts a Thread of Claude Code with, as the pane keeps it.
const CLAUDE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-1 -- npx -y @agentclientprotocol/claude-agent-acp";

/// The names that the card drew for `command`, whose `npx` is not there.
fn names_of_the_card_without_node(cx: &mut TestAppContext, command: &str) -> Vec<String> {
    let room = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.started_as(command);
            terminal.command_over(Some(127), cx);
        });
    });
    spots(cx, room.handle).keys().cloned().collect()
}

#[gpui_kit::test]
fn the_card_of_claude_code_without_node_js_gives_ways_on_that_do_not_install_the_agent(cx: &mut TestAppContext) {
    // Claude Code may be installed, and Node.js is what the card tells a person to get: its install line and the page of Agents would send them to the wrong thing.
    let names = names_of_the_card_without_node(cx, CLAUDE);
    for wanted in ["chat-state-retry", "chat-state-close"] {
        assert!(names.iter().any(|name| name == wanted), "{wanted} is drawn: {names:?}");
    }
    for unwanted in ["chat-ended-install", "agent-install-terminal", "chat-state-open-agents"] {
        assert!(!names.iter().any(|name| name.starts_with(unwanted)), "{unwanted} is not offered where Node.js is what is missing: {names:?}");
    }
}

#[gpui_kit::test]
fn the_card_of_codex_without_node_js_gives_ways_on_that_do_not_install_the_agent(cx: &mut TestAppContext) {
    let names = names_of_the_card_without_node(cx, CODEX);
    for wanted in ["chat-state-retry", "chat-state-close"] {
        assert!(names.iter().any(|name| name == wanted), "{wanted} is drawn: {names:?}");
    }
    for unwanted in ["chat-ended-install", "agent-install-terminal", "chat-state-open-agents"] {
        assert!(!names.iter().any(|name| name.starts_with(unwanted)), "{unwanted} is not offered where Node.js is what is missing: {names:?}");
    }
}
