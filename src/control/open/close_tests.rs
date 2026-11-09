//! `cursio -e COMMAND --close` (`build96_tabs_panes_keys_moves`, t11): the tab ends itself when its program ends well, and a program that
//! fails leaves the tab open with what it printed, until Return. The line that is typed into the new tab is run here by a plain `sh` with
//! nothing on its standard input (a Return that is never pressed reads as the end of the input), so what it prints and the code it ends
//! with are what the tab would show and what the pane would end with.

use super::*;
#[cfg(unix)]
use std::process::{Command, Stdio};

/// The line that `-e --close` types for `line`, without the `exec` that makes the tab's shell the program and without the Return that sends it.
#[cfg(unix)]
fn typed_without_exec(line: &str) -> String {
    let typed = typed_to_close(line);
    let typed = typed.strip_suffix('\r').expect("it is sent with a Return");
    typed.strip_prefix("exec ").expect("the shell becomes the program").to_string()
}

/// What the typed line prints (standard output and standard error together) and the code it ends with.
#[cfg(unix)]
fn run(line: &str) -> (String, i32) {
    let output = Command::new("sh")
        .arg("-c")
        .arg(typed_without_exec(line))
        .stdin(Stdio::null())
        .output()
        .expect("sh runs");
    let mut said = String::from_utf8_lossy(&output.stdout).into_owned();
    said.push_str(&String::from_utf8_lossy(&output.stderr));
    (said, output.status.code().expect("it ended by itself"))
}

#[cfg(unix)]
#[test]
fn a_program_that_ends_well_ends_the_tab_at_once_with_nothing_added() {
    assert_eq!(run("true"), (String::new(), 0));
    assert_eq!(run("echo hello"), ("hello\n".to_string(), 0));
}

#[cfg(unix)]
#[test]
fn a_program_that_fails_leaves_what_it_printed_and_says_how_it_ended_and_waits_for_return() {
    let (said, code) = run("echo oops; exit 3");
    assert_eq!(code, 3, "the pane ends with the program's own code once Return is pressed");
    assert!(said.starts_with("oops\n"), "what the program printed comes first: {said:?}");
    assert!(said.contains("ended with code 3") && said.contains("press Return to close"), "{said:?}");
    let (said, code) = run("false");
    assert_eq!((code, said.contains("ended with code 1")), (1, true), "{said:?}");
    // A name that does not exist is the shell's own 127.
    let (said, code) = run("no-such-program-for-the-close-test");
    assert_eq!(code, 127, "{said:?}");
    assert!(said.contains("ended with code 127"), "{said:?}");
}

#[cfg(unix)]
#[test]
fn the_line_is_one_word_of_the_script_so_quotes_and_operators_in_it_are_the_programs_own() {
    assert_eq!(run("printf '%s' \"it's\"").0, "it's");
    assert_eq!(run("true && echo yes || echo no"), ("yes\n".to_string(), 0));
    assert_eq!(run("false || echo recovered"), ("recovered\n".to_string(), 0));
    assert_eq!(run("echo one; echo two").0, "one\ntwo\n");
}

#[test]
fn the_power_a_line_asks_for_is_read_from_what_is_typed_as_it_is_from_the_line() {
    for line in ["htop", "ls -la", "claude --dangerously-skip-permissions"] {
        assert_eq!(power::asked_by(&typed_to_close(line)), power::asked_by(line), "{line}");
    }
    assert_eq!(power::asked_by(&typed_to_close("claude --dangerously-skip-permissions")), Level::Full);
}

#[test]
fn close_does_not_go_with_wait_and_a_command_is_still_wanted() {
    let said = run_in_tab(&["--close".to_string(), "--wait".to_string(), "ls".to_string()]).unwrap_err();
    assert!(said.contains("--close does not go with --wait"), "{said}");
    let said = run_in_tab(&["--close".to_string()]).unwrap_err();
    assert!(said.contains("-e wants a command"), "{said}");
}

#[test]
fn the_help_and_the_flag_say_what_close_does() {
    assert!(E_USAGE.contains("--close") && E_USAGE.contains("fails"), "{E_USAGE}");
}
