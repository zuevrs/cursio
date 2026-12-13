//! A Thread that runs on a Computer that said which programs it has is judged by them, and not by the folders of this Mac (`program_missing_among`, `screen_program_missing_among`,
//! `ended_from_log_among`, `end_thread_among`). Each test is one Computer: the names it told. No disk is read, and what this Mac has is no word of the Computer's.

use super::*;
use crate::chat::ChatLog;
use std::collections::HashSet;

/// The program of an agent that is on no machine that runs the tests.
const OWN: &str = "told-programs-agent-7e1";

/// What a Thread of Claude Code that goes through `npx` is started with, as the pane keeps it.
const CLAUDE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp";

/// A Computer that told these names.
fn computer(programs: &[&str]) -> HashSet<String> {
    programs.iter().map(|program| program.to_string()).collect()
}

/// A Thread of Claude Code whose program is `program`.
fn thread_of(program: &str) -> String {
    format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- {program} acp")
}

#[test]
fn a_name_is_missing_among_the_programs_of_a_computer_only_when_it_did_not_tell_it() {
    assert!(!program_missing_among(&thread_of(OWN), &computer(&[OWN])));
    assert!(program_missing_among(&thread_of(OWN), &computer(&[])));
    assert!(program_missing_among(&thread_of(OWN), &computer(&["claude", "codex"])), "the programs of other agents are no word for this one");
    // What this Mac has is no word of the Computer's: `sh` is on any computer that runs the tests, and the Computer did not tell it.
    assert!(program_missing_among(&thread_of("sh"), &computer(&[])));
    assert!(!program_missing_among(&thread_of("sh"), &computer(&["sh"])));
    assert!(!program_missing_among("claude --resume x", &computer(&[])), "a command that is no Thread has none missing");
}

#[test]
fn a_way_is_not_judged_among_the_programs_of_a_computer_whichever_system_it_has() {
    // The list holds names, and this Mac's disk is not the Computer's: neither says whether a program that was given as a way is there.
    for program in ["/opt/agent/bin/agent", "C:\\tools\\agent.exe", "C:/tools/agent.exe", "\"C:\\Program Files\\nodejs\\agent.cmd\""] {
        let command = format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- {program} --flag");
        assert!(!program_missing_among(&command, &computer(&[])), "{program}");
        assert!(!screen_program_missing_among("Claude Code", &command, &computer(&[])), "{program}");
    }
}

#[test]
fn the_screen_of_an_agent_that_goes_through_node_is_out_of_reach_only_where_the_computer_has_neither_node_nor_the_agent() {
    // The agent's own program is there and Node is not: the adapter cannot be started, and the agent's own screen can.
    assert!(program_missing_among(CLAUDE, &computer(&["claude"])));
    assert!(!screen_program_missing_among("Claude Code", CLAUDE, &computer(&["claude"])));
    // Neither is there: no screen to go to.
    assert!(screen_program_missing_among("Claude Code", CLAUDE, &computer(&[])));
    // The program of another agent is no screen for this one.
    assert!(screen_program_missing_among("Claude Code", CLAUDE, &computer(&["codex"])));
    // With Node there the launcher is not what is missing: the question is not asked.
    assert!(!program_missing_among(CLAUDE, &computer(&["npx"])));
    assert!(!screen_program_missing_among("Claude Code", CLAUDE, &computer(&["npx"])));
}

#[test]
fn the_screen_of_a_thread_whose_launcher_is_the_agent_itself_is_there_when_the_computer_tells_the_program() {
    let own = "\"$CURSIO_BIN\" acp --name \"omp\" -- omp acp";
    assert!(screen_program_missing_among("omp", own, &computer(&["claude", "codex"])));
    assert!(!screen_program_missing_among("omp", own, &computer(&["omp"])));
}

#[test]
fn a_thread_whose_program_never_spoke_is_not_installed_only_where_the_computer_does_not_tell_it() {
    let command = thread_of(OWN);
    let end = |shell_exit: Option<i32>, told: &HashSet<String>| end_thread_among(&mut ChatLog::default(), shell_exit, false, Some(&command), told);
    assert_eq!(end(Some(1), &computer(&[OWN])), Ended { code: Some(1), why: Why::Stopped });
    assert_eq!(end(Some(1), &computer(&[])), Ended { code: Some(1), why: Why::NotInstalled });
    assert_eq!(end(None, &computer(&[])), Ended { code: None, why: Why::NotInstalled });
    // The shell of the Computer said that it could not find the program: that is its word, whatever its own list says.
    assert_eq!(end(Some(127), &computer(&[OWN])), Ended { code: Some(127), why: Why::NotInstalled });
    // Where this Mac judges, the same Thread is the other way about: this Mac does not have the program.
    assert_eq!(end_thread(&mut ChatLog::default(), Some(1), false, Some(&command)).why, Why::NotInstalled);
}

#[test]
fn an_ended_thread_that_never_came_up_is_read_by_the_programs_of_its_computer() {
    let command = thread_of(OWN);
    let log = ChatLog { over: true, ..ChatLog::default() };
    assert_eq!(ended_from_log_among(&log, Some(&command), &computer(&[OWN])).why, Why::Stopped);
    assert_eq!(ended_from_log_among(&log, Some(&command), &computer(&[])).why, Why::NotInstalled);
    assert_eq!(ended_from_log(&log, Some(&command)).why, Why::NotInstalled, "this Mac does not have it, and judges as it did");
    // A Thread that was up is none that was not found, wherever it ran.
    let up = ChatLog { over: true, ready: true, ..ChatLog::default() };
    assert_eq!(ended_from_log_among(&up, Some(&command), &computer(&[])).why, Why::Stopped);
}
