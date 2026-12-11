//! The program that a Thread's start could not run, as the quiet note of `cursio acp` says it (`not_run_program`), and the command that the words of the card are read from
//! (`command_for_reason`). A Thread of Claude Code or Codex runs through an adapter that `npx` starts, and the adapter is only fetched for an agent whose own program is on the
//! computer (`adapters::missing_program`). Where the own program is what is not there, the card says that the agent is not installed, and never that Node.js is missing; where `npx`
//! is what is not there, it says Node.js, as it always did.

use super::*;
use crate::chat::{ChatLog, Event};

const CLAUDE_LINE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp@0.115.1";
const CODEX_LINE: &str = "\"$CURSIO_BIN\" acp --name \"Codex\" -- npx -y @agentclientprotocol/codex-acp@2.13.0";
/// The launcher as Windows writes it, with a way that has no blank in it: how a way with one is cut is the business of `os_exec::program_of`, which is read differently on each system.
const WINDOWS_LINE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- C:\\nodejs\\npx.cmd -y @agentclientprotocol/claude-agent-acp@0.115.1";
const OPENCODE_LINE: &str = "\"$CURSIO_BIN\" acp --name \"OpenCode\" -- /bin/sh acp";

/// The events that `cursio acp` writes where `program` could not be run. The build with the window asks the function that makes them, so that a change of the note's words is a red test
/// here and not a card that says the wrong thing; the build with no window has no Thread to tell a failed start (`testkit::engine::acp`), and makes the note as that function does.
#[cfg(feature = "gui")]
fn events_of_a_start_that_could_not_run(who: &str, program: &str) -> Vec<Event> {
    use crate::testkit::acp::{parse_args as parse_acp_args, spawn_failure_events};
    let args: Vec<String> = ["--name", who, "--cwd", "/tmp", "--", program, "acp"].into_iter().map(str::to_string).collect();
    let options = parse_acp_args(&args, true, true, 80).expect("valid acp args");
    spawn_failure_events(&options, program, &std::io::Error::from(std::io::ErrorKind::NotFound)).2.into()
}

#[cfg(not(feature = "gui"))]
fn events_of_a_start_that_could_not_run(_who: &str, program: &str) -> Vec<Event> {
    let error = std::io::Error::from(std::io::ErrorKind::NotFound);
    vec![
        Event::Note { text: "the agent ended (exit code 127)".to_string(), bad: true },
        Event::Note { text: format!("cursio: acp: cannot run {program}: {}", crate::io_words::why_not_run(program, &error)), bad: false },
        Event::Over,
    ]
}

/// What the window hears of a start that ended because `program` could not be run.
fn log_of_a_start_that_could_not_run(who: &str, program: &str) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events_of_a_start_that_could_not_run(who, program) {
        log.apply(event);
    }
    log
}

/// A log that holds one note, as a program other than `cursio acp` or a damaged line may leave it.
fn log_with_note(text: &str, bad: bool) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Note { text: text.to_string(), bad });
    log
}

#[test]
fn the_program_that_could_not_be_run_is_read_from_the_note_of_the_start() {
    for program in ["claude", "/usr/local/bin/npx", "C:\\Program Files\\nodejs\\npx.cmd", "/opt/my agent/claude", "/nonexistent/opencode"] {
        assert_eq!(not_run_program(&log_of_a_start_that_could_not_run("Claude Code", program)), Some(program), "{program}");
    }
}

#[test]
fn a_log_that_has_no_such_note_says_no_program() {
    assert_eq!(not_run_program(&ChatLog::default()), None);
    for (text, bad) in [
        // The note of a program that did start and ended.
        ("the agent ended (exit code 1)", true),
        // The words of another failure that begin alike.
        ("cursio: acp: cannot read the agent's reply", false),
        // The note without a reason after the program, a program with no name, and a note that is only the words that lead to one.
        ("cursio: acp: cannot run claude", false),
        ("cursio: acp: cannot run : it is not there", false),
        ("cursio: acp: cannot run ", false),
        // A note that is marked as a failure of its own is another line, never this one.
        ("cursio: acp: cannot run claude: it is not there", true),
    ] {
        assert_eq!(not_run_program(&log_with_note(text, bad)), None, "{text:?} (bad: {bad})");
    }
}

#[test]
fn where_the_agents_own_program_was_not_found_the_card_says_it_is_not_installed_and_never_that_node_is_missing() {
    let not_installed = |who: &str| ended_line(who, Some(127), Why::NotInstalled);
    let node = |who: &str| crate::welcome::plan::node_words(&[who]);
    // (who, the program that could not be run, the command of the pane, what the card says)
    let cases: [(&str, &str, Option<&str>, String); 9] = [
        // The own program is what is not there: the launcher of the adapter is no fault.
        ("Claude Code", "claude", Some(CLAUDE_LINE), not_installed("Claude Code")),
        ("Codex", "codex", Some(CODEX_LINE), not_installed("Codex")),
        ("Claude Code", "C:\\Users\\me\\AppData\\Roaming\\npm\\claude.cmd", Some(WINDOWS_LINE), not_installed("Claude Code")),
        // The launcher is what is not there: it is Node.js, however the program is written.
        ("Claude Code", "npx", Some(CLAUDE_LINE), node("Claude Code")),
        ("Claude Code", "/usr/local/bin/npx", Some(CLAUDE_LINE), node("Claude Code")),
        ("Claude Code", "C:\\nodejs\\npx.cmd", Some(WINDOWS_LINE), node("Claude Code")),
        ("Claude Code", "NPX.CMD", Some(WINDOWS_LINE), node("Claude Code")),
        // A pane that was started again with a program that is there is read by the new line, and a line that is no adapter's has no Node.js in it.
        ("OpenCode", "/nonexistent/opencode", Some(OPENCODE_LINE), not_installed("OpenCode")),
        // Nothing is known of the command: the card says no more than that the agent is not installed.
        ("Claude Code", "claude", None, not_installed("Claude Code")),
    ];
    for (who, program, command, expected) in cases {
        let log = log_of_a_start_that_could_not_run(who, program);
        let read = command_for_reason(Some(&log), command);
        let ended = Ended { code: Some(127), why: Why::NotInstalled };
        assert_eq!(ended_reason(who, &ended, read, &[]), expected, "{who}, {program}, {command:?}");
    }
}

#[test]
fn a_start_is_read_by_its_own_command_where_nothing_says_which_program_could_not_run() {
    for command in [Some(CLAUDE_LINE), Some(WINDOWS_LINE), Some(OPENCODE_LINE), Some("claude"), Some(""), None] {
        // No log at all, a log with no note, and the notes that name no program.
        assert_eq!(command_for_reason(None, command), command, "no log, {command:?}");
        assert_eq!(command_for_reason(Some(&ChatLog::default()), command), command, "no note, {command:?}");
        for text in ["cursio: acp: cannot run : it is not there", "cursio: acp: cannot run claude", "the agent ended (exit code 127)"] {
            assert_eq!(command_for_reason(Some(&log_with_note(text, false)), command), command, "{text:?}, {command:?}");
        }
    }
}

#[test]
fn a_command_that_is_no_line_of_cursio_is_never_dropped() {
    // The pane of an agent's own screen is started with the program itself, and a line that is not `cursio acp -- ...` has no launcher to read.
    let log = log_of_a_start_that_could_not_run("Claude Code", "claude");
    for command in ["claude", "claude --resume abc", "npx -y something", "'", "\"$CURSIO_BIN\" acp", "\"$CURSIO_BIN\" acp --name \"X\" --"] {
        assert_eq!(command_for_reason(Some(&log), Some(command)), Some(command), "{command:?}");
    }
}
