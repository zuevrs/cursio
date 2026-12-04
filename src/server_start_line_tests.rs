//! The line that a plugin has typed into a pane that it makes (`panes.spawn`, `agents.start`) is typed with the Return, as every line that is typed is (`say_bytes`), and is judged as
//! the lines that it was given.
//!
//! The console of Windows reads an `\n` as Ctrl+Enter: the shell there keeps the line, typed and not run, and the pane that the plugin made sits at its prompt with the command on it
//! (looked at in a pane of `cmd`: `echo` and an `\n` shows the line and no answer, `echo` and an `\r` runs it). A shell on a Unix takes either end. So the line is typed with an `\r` for
//! every line end; but the cap on what a plugin may start reads an `\n` as the end of a command and an `\r` as a blank, so a line that was made with the `\r` in it was read as one command:
//! a comment, or the words of `cursio acp` (which end at a `--`), swallowed the agent that stood on the next line, and the start of it that was refused as an `\n` line was let through.

use super::*;

/// The pane of these tests (a pane's number is the key of stores that every test of the binary shares, so this one is unusual).
const SHELL: u32 = 4320;

fn launch_of(input: String) -> Launch {
    Launch { cwd: None, input: Some(input), name: None, idem: None, parent_pane: None, tab: false }
}

#[test]
fn a_start_line_is_typed_with_the_return_for_every_line_end() {
    let server = Server::new_test_server();
    let typed = server.add_test_shell(SHELL);
    let pane = server.pane(SHELL).expect("the pane that was added");
    for (line, bytes) in [
        ("cargo test\n", "cargo test\r"),
        ("cargo test\r", "cargo test\r"),
        ("cargo test\r\n", "cargo test\r"),
        ("cd work\ncargo test\n", "cd work\rcargo test\r"),
        ("cd work\r\ncargo test\r\n", "cd work\rcargo test\r"),
        ("cargo test", "cargo test"),
    ] {
        server.type_start_line(&pane, line.to_string());
        assert_eq!(typed.try_recv(), Ok(bytes.as_bytes().to_vec()), "{line:?}");
    }
}

#[test]
fn what_a_plugin_starts_is_judged_as_the_lines_that_it_gave_and_not_as_the_line_that_is_typed() {
    let server = Server::new_test_server();
    for command in [
        "echo hi # a comment\nclaude --dangerously-skip-permissions",
        "cursio acp --name x\nclaude --dangerously-skip-permissions",
        "cd work\nclaude --dangerously-skip-permissions",
        "claude --dangerously-skip-permissions",
    ] {
        for (door, line) in [("panes.spawn", spawn_line(command)), ("agents.start", crate::os_shell::start_line_in(crate::os_shell::Dialect::Posix, command, None).unwrap())] {
            assert_eq!(crate::vendors::power::asked_by(&line), crate::vendors::power::asked_by(command), "{door}: {command:?} is read as {line:?}");
            let judged = server.check_plugin_power("demo", &launch_of(line.clone()));
            assert!(judged.is_err(), "{door}: {command:?} was let through as {line:?}");
        }
    }
}

#[test]
fn the_lines_of_a_start_have_a_line_end_each_and_the_prompt_is_a_word_of_the_line() {
    assert_eq!(spawn_line("cargo test"), "cargo test\n");
    assert_eq!(spawn_line("cargo test\n"), "cargo test\n");
    let posix = |command: &str, prompt: Option<&str>| crate::os_shell::start_line_in(crate::os_shell::Dialect::Posix, command, prompt);
    assert_eq!(posix("claude", None).as_deref(), Some("claude\n"));
    assert_eq!(posix("claude", Some(" \n ")).as_deref(), Some("claude\n"));
    assert_eq!(posix("claude", Some("it's here")).as_deref(), Some("claude 'it'\\''s here'\n"));
}
