//! A Thread that is brought back where there is no Node.js says what is missing (b1905, the Windows laptop). Claude Code, Codex and pi go through an npm adapter that a line with
//! `npx` starts, so on a PC with no Node.js the Thread of a resumed session found no `npx` and its card said `Claude Code is not installed`, which sent a person to install a
//! program that was there; only the first screen said that it is Node.js that was not found. The card says the same sentence as the first screen, in its words.

use super::*;
use crate::welcome::plan;

/// What a restart starts a Thread of Claude Code with, as the pane keeps it.
const RESUMED: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-1 -- npx -y @agentclientprotocol/claude-agent-acp";

#[test]
fn the_card_of_a_thread_whose_npx_is_not_there_says_that_node_js_was_not_found_in_the_words_of_the_first_screen() {
    let said = not_installed_reason("Claude Code", Some(127), Some(RESUMED));
    assert_eq!(said, "Node.js was not found, and the Thread of Claude Code needs it: get it at https://nodejs.org, then start Cursio again.");
    assert_eq!(said, plan::node_words(&["Claude Code"]), "one sentence, made in one place, for the first screen and for the Thread");
    // The launcher of Windows is a file with an ending, and a Thread with no name of its own says the agent.
    let windows = RESUMED.replace(" -- npx ", " -- npx.cmd ");
    assert_eq!(not_installed_reason("Claude Code", None, Some(&windows)), said, "`npx.cmd` is the same launcher");
    assert!(not_installed_reason("", Some(127), Some(RESUMED)).starts_with("Node.js was not found, and the Thread of the agent needs it"), "a Thread that has no name yet");
}

#[test]
fn the_card_of_a_thread_whose_own_program_is_not_there_says_that_the_agent_is_not_installed_as_before() {
    let own = "\"$CURSIO_BIN\" acp --name \"Codex\" --resume sess-2 -- codex-acp";
    assert_eq!(not_installed_reason("Codex", Some(127), Some(own)), "Codex is not installed");
    assert_eq!(not_installed_reason("Codex", None, None), "Codex is not installed", "no command is known");
    assert_eq!(not_installed_reason("", Some(127), None), "The agent is not installed");
    assert_eq!(not_installed_reason("Codex", Some(127), Some("not a cursio line")), "Codex is not installed");
    // An `npx` that is a word of the agent's own arguments is no launcher.
    let later = "\"$CURSIO_BIN\" acp --name \"Codex\" -- codex-acp --note npx";
    assert_eq!(not_installed_reason("Codex", Some(127), Some(later)), "Codex is not installed");
}
