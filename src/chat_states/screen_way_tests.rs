//! The way to the agent's own screen from a Thread that did not start (`pack_adapter_first_start_offline_1203`, the owner's A1223d: «не переключиться никак»). A Thread of Claude Code, Codex
//! or pi starts through `npx`, so a computer that has the agent and no Node.js had a card with a retry that could not work and no door to the agent's screen, which was there all the time.
//! A computer that has neither has no screen to offer, and a Thread whose launcher is the agent's own program is as it always was. Each test is one computer: the folders it looks in are given.

// Each computer here is a folder with shell scripts in it, so every test of this file runs where a shell script does, and so do the names that they use.
#[cfg(unix)]
use super::ended::{program_missing_in, screen_program_missing_in};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// What a Thread of Claude Code is started with, as the pane keeps it.
#[cfg(unix)]
const CLAUDE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp";

/// One computer: a folder that holds the programs it is given and is the only folder a program is looked for in.
#[cfg(unix)]
fn computer(name: &str, programs: &[&str]) -> (Scratch, Vec<std::path::PathBuf>) {
    let root = Scratch::new(name);
    root.create();
    for program in programs {
        stage::executable(&root.join(program), "#!/bin/sh\nexit 0\n");
    }
    let dirs = vec![root.path().to_path_buf()];
    (root, dirs)
}

#[cfg(unix)]
#[test]
fn a_computer_with_claude_code_and_no_node_still_has_the_screen_of_claude_code_to_go_to() {
    let (_root, dirs) = computer("screen_way_claude_no_node", &["claude"]);
    assert!(program_missing_in(CLAUDE, &dirs), "no npx here: the adapter cannot be started");
    assert!(!screen_program_missing_in("Claude Code", CLAUDE, &dirs), "the agent's own program is here, and that is what its screen runs");
}

#[cfg(unix)]
#[test]
fn a_computer_with_neither_has_no_screen_to_offer_and_a_computer_with_node_is_not_asked() {
    let (_none, nothing) = computer("screen_way_nothing", &[]);
    assert!(screen_program_missing_in("Claude Code", CLAUDE, &nothing), "neither Node nor the agent: there is no screen to go to");
    // With Node there the launcher is not what is missing: the question is not asked, whatever else the computer has.
    let (_node, with_node) = computer("screen_way_node_only", &["npx", "node"]);
    assert!(!program_missing_in(CLAUDE, &with_node));
    assert!(!screen_program_missing_in("Claude Code", CLAUDE, &with_node));
}

#[cfg(unix)]
#[test]
fn a_thread_whose_launcher_is_the_agent_itself_asks_as_it_always_did() {
    // omp is its own launcher: its program missing is its screen missing, whatever else this computer has.
    let own = "\"$CURSIO_BIN\" acp --name \"omp\" -- omp acp";
    let (_other, dirs) = computer("screen_way_other_agent", &["claude", "codex"]);
    assert!(program_missing_in(own, &dirs));
    assert!(screen_program_missing_in("omp", own, &dirs));
    let (_has, with_omp) = computer("screen_way_omp", &["omp"]);
    assert!(!screen_program_missing_in("omp", own, &with_omp));
    // A path that was given is the caller's own: it is not looked for by name, and Claude Code's program elsewhere does not stand in for it.
    let given = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /nonexistent/claude-agent-acp";
    assert!(screen_program_missing_in("Claude Code", given, &dirs));
}

#[cfg(unix)]
#[test]
fn the_other_adapter_agents_have_their_own_program_for_a_screen_too() {
    let codex = "\"$CURSIO_BIN\" acp --name \"Codex\" -- npx -y @agentclientprotocol/codex-acp";
    let (_root, dirs) = computer("screen_way_codex", &["codex"]);
    assert!(program_missing_in(codex, &dirs));
    assert!(!screen_program_missing_in("Codex", codex, &dirs));
    // The program of another agent is no screen for this one.
    assert!(screen_program_missing_in("Claude Code", CLAUDE, &dirs));
}

/// The buttons that the card of a start that failed offers for a computer that has Claude Code and no Node: the screen is one of them, and `Close tab` is the last.
#[cfg(unix)]
#[test]
fn the_card_for_such_a_computer_offers_the_screen_the_retry_and_the_way_out() {
    let (_root, dirs) = computer("screen_way_buttons", &["claude"]);
    let missing = screen_program_missing_in("Claude Code", CLAUDE, &dirs);
    let buttons = dead_end_buttons(DeadEnd::NotInstalled, "Claude Code", "Node.js was not found", true, missing, false, true);
    assert!(buttons.contains(&DeadEndButton::OpenInTerminal), "{buttons:?}");
    assert!(buttons.contains(&DeadEndButton::TryAgain), "{buttons:?}");
    assert_eq!(buttons.last(), Some(&DeadEndButton::CloseTab), "{buttons:?}");
    let (_none, nothing) = computer("screen_way_buttons_none", &[]);
    let missing = screen_program_missing_in("Claude Code", CLAUDE, &nothing);
    let buttons = dead_end_buttons(DeadEnd::NotInstalled, "Claude Code", "Node.js was not found", true, missing, false, true);
    assert!(!buttons.contains(&DeadEndButton::OpenInTerminal), "no program, no screen: {buttons:?}");
    assert_eq!(buttons.last(), Some(&DeadEndButton::CloseTab), "{buttons:?}");
}
