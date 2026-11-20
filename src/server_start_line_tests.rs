//! The line that a plugin has typed into a pane that it makes (`panes.spawn`, `agents.start`) ends with the Return, as every line that is typed does (`say_bytes`).
//!
//! The console of Windows reads an `\n` as Ctrl+Enter: the shell there keeps the line, typed and not run, and the pane that the plugin made sits at its prompt with the
//! command on it (looked at in a pane of `cmd`: `echo` and an `\n` shows the line and no answer, `echo` and an `\r` runs it). A shell on a Unix takes either end.

use super::{agent_line, spawn_line};

#[test]
fn a_command_that_a_plugin_has_spawned_is_typed_with_the_return_and_with_no_other_line_end() {
    assert_eq!(spawn_line("cargo test"), "cargo test\r");
    // One that has its end is not given a second, whichever end it has.
    assert_eq!(spawn_line("cargo test\n"), "cargo test\r");
    assert_eq!(spawn_line("cargo test\r\n"), "cargo test\r");
    assert_eq!(spawn_line("cargo test\r"), "cargo test\r");
    // The lines of a command that has several are ended as a person's Return ends them, as `say_bytes` does it.
    assert_eq!(spawn_line("cd work\ncargo test"), "cd work\rcargo test\r");
    assert_eq!(spawn_line("cd work\r\ncargo test\r\n"), "cd work\rcargo test\r");
}

#[test]
fn an_agent_that_a_plugin_has_started_is_typed_with_the_return_and_with_no_other_line_end() {
    assert_eq!(agent_line("claude", None), "claude\r");
    assert_eq!(agent_line("claude", Some("")), "claude\r");
    assert_eq!(agent_line("claude", Some("  \n ")), "claude\r");
    for prompt in ["fix it", "it's here", "one\ntwo", "one\r\ntwo\r\n"] {
        let line = agent_line("claude", Some(prompt));
        assert!(line.starts_with("claude '") && line.ends_with("'\r"), "{prompt:?}: {line:?}");
        assert!(!line.contains('\n'), "{prompt:?}: {line:?}");
        assert_eq!(line.matches('\r').count(), 1 + prompt.trim().replace("\r\n", "\n").matches('\n').count(), "{prompt:?}: {line:?}");
    }
}
