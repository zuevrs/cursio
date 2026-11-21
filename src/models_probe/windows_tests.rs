//! A command that is read, as Windows runs one: a line of `cmd` where the tests of a Unix run `sh`, and a script shim under the agent's own name where an agent that npm put there is one.
//! No real agent runs: the scripts are of the test's own, in a folder of its own.

use super::*;
use crate::testkit::scratch::Scratch;

fn cmd_line(name: &str, text: &str, within: Duration) -> Result<String, String> {
    let scratch = Scratch::new(name);
    run_command(Path::new("cmd"), &["/d", "/c", text], scratch.create(), within)
}

#[test]
fn a_line_that_prints_is_read_to_its_end_and_an_error_says_what_the_program_said() {
    assert_eq!(cmd_line("windows-run-prints", "echo a/b&echo c/d", Duration::from_secs(20)), Ok("a/b\r\nc/d\r\n".to_string()));
    let failed = cmd_line("windows-run-fails", "echo not signed in 1>&2&echo second line 1>&2&exit /b 3", Duration::from_secs(20)).expect_err("an exit with a code is an error");
    assert!(failed.contains("code 3") && failed.contains("second line"), "{failed}");
    let silent = cmd_line("windows-run-silent", "exit /b 7", Duration::from_secs(20)).expect_err("an error with nothing said");
    assert!(silent.contains("code 7"), "{silent}");
    assert_eq!(cmd_line("windows-run-nothing", "exit /b 0", Duration::from_secs(20)), Ok(String::new()), "a program that prints nothing is ended well, and is no list (`read_in`)");
}

#[test]
fn a_line_that_never_ends_is_ended_at_the_limit() {
    let then = Instant::now();
    let why = cmd_line("windows-run-never", "ping -n 60 127.0.0.1 >nul", Duration::from_millis(600)).expect_err("it did not answer");
    assert!(why.contains("did not answer"), "{why}");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "the limit was kept: {:?}", then.elapsed());
}

#[test]
fn a_line_that_prints_without_end_is_stopped_at_four_mebibytes() {
    let then = Instant::now();
    let flood = "for /l %i in (1,1,500000) do @echo provider/model-0123456789012345678901234567890123456789012345678901234567";
    let why = cmd_line("windows-run-flood", flood, Duration::from_secs(60)).expect_err("more than a list can be");
    assert!(why.contains("more than 4 MiB"), "{why}");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(40)), "{:?}", then.elapsed());
}

#[test]
fn a_program_that_is_not_there_says_so() {
    let scratch = Scratch::new("windows-run-missing");
    let why = run_command(&scratch.create().join("no-such-program.exe"), &[], scratch.create(), Duration::from_secs(5)).expect_err("it is not there");
    assert!(why.starts_with("cannot run"), "{why}");
}

/// What npm puts under the name of an agent on Windows is a script, `NAME.cmd`: the places that programs are looked for find it by the endings of PATHEXT, and it runs where the card says.
#[test]
fn a_script_shim_under_the_name_of_the_agent_is_found_and_run_in_a_folder_of_its_own_and_gives_the_models() {
    let scratch = Scratch::new("windows-read-shim");
    let dir = scratch.create();
    let log = dir.join("where.log");
    // The redirection stands first: a line that ends in a digit before `>` would redirect that handle and not the text.
    let shim = format!("@echo off\r\n>>\"{0}\" echo %CD%\r\n>>\"{0}\" echo %*\r\necho anthropic/claude\r\necho openai/gpt-5\r\n", log.display());
    std::fs::write(dir.join("opencode.cmd"), shim).unwrap();
    let plan = Plan::Command { program: "opencode", argv: &["models"], parse: Parse::Slugs, within: Duration::from_secs(20) };
    let read = read_in(&plan, "OpenCode", &[dir.to_path_buf()], None).expect("the models");
    assert_eq!(
        read,
        vec![("anthropic/claude".to_string(), "anthropic/claude".to_string()), ("openai/gpt-5".to_string(), "openai/gpt-5".to_string())]
    );
    let told = std::fs::read_to_string(&log).unwrap();
    let mut lines = told.lines();
    let folder = lines.next().expect("where it ran");
    assert!(folder.contains("cursio-write-"), "a folder of Cursio's own, which every list of sessions leaves out: {folder}");
    assert!(!Path::new(folder).exists(), "and it is taken away at the end: {folder}");
    assert_eq!(lines.next(), Some("models"), "the words of the card and no other");
}
