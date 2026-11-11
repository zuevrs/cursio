//! What the list of agents asks of their programs on Windows: `--version` (and `auth status` where an agent has such a command), each within a time,
//! and the answer a person reads as `version` and `signed in`. On Windows the programs of Node that npm puts on the PATH are batch files
//! (`claude.cmd`, `opencode.cmd`, `pi.cmd`), and the list said `version unknown` and `signed in: unknown` for every one of them. The ones
//! here are the programs of a test's own (a batch file that prints a line), never an agent.

use super::*;
use crate::testkit::scratch::Scratch;

/// How long a stand-in is given to answer. A file that has never run is looked at by the system's security software before it runs, and these tests ask
/// what a stand-in says and not how soon it starts: a program that answers does not take the time, and one that never would still ends the test.
const STAND_IN_WITHIN: Duration = Duration::from_secs(20);

/// A batch file of a test's own, with the line ends of one.
fn batch(dir: &Path, name: &str, lines: &[&str]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, lines.iter().map(|line| format!("{line}\r\n")).collect::<String>()).unwrap();
    path
}

/// The program that `ping` is: a Windows has it, and it runs for as long as it is told to.
fn ping(seconds: u32) -> std::process::Child {
    Command::new("ping").args(["-n", &(seconds + 1).to_string(), "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::null()).spawn().expect("ping starts")
}

#[test]
fn a_program_that_has_ended_and_has_not_been_waited_for_is_told_as_ended_by_its_number_and_one_that_runs_is_not() {
    let mut program = ping(60);
    let pid = program.id() as crate::os_process::Pid;
    assert!(!has_exited_unreaped(pid), "a program that runs has not ended");
    program.kill().unwrap();
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    while !has_exited_unreaped(pid) {
        assert!(Instant::now() < until, "a program that was ended is still told as one that runs: every program that is asked for its version waits out its time");
        std::thread::sleep(Duration::from_millis(10));
    }
    // It is still the program of that number, and it is waited for after it was seen to have ended, as every caller does.
    assert!(program.wait().is_ok());
    assert!(has_exited_unreaped(pid), "and the number says so while the program is held");
}

#[test]
fn the_version_of_a_program_of_windows_is_the_first_line_that_it_says() {
    let cmd = crate::os_shell::cmd_program();
    assert_eq!(version_of_binary_within(&cmd, &["/d", "/c", "echo", "1.2.3"], STAND_IN_WITHIN).as_deref(), Some("1.2.3"));
}

#[test]
fn the_version_of_a_cmd_file_that_prints_one_is_what_it_prints() {
    let dir = Scratch::new("probe-cmd");
    dir.create();
    let shim = batch(&dir, "agent.cmd", &["@echo off", "echo 1.2.3"]);
    assert_eq!(version_of_binary_within(&shim, &["--version"], STAND_IN_WITHIN).as_deref(), Some("1.2.3"));
    // What npm puts on the PATH for a program of Node asks for its arguments and says its own words besides: the argument that it was given is read.
    let asked = batch(&dir, "asked.cmd", &["@echo off", "if \"%~1\"==\"--version\" (echo asked 4.5.6) else (echo not asked 0.0.0)"]);
    assert_eq!(version_of_binary_within(&asked, &["--version"], STAND_IN_WITHIN).as_deref(), Some("asked 4.5.6"));
}

#[test]
fn the_list_of_agents_says_the_version_and_the_sign_in_of_an_agent_that_is_a_cmd_file() {
    let root = Scratch::new("probe-roster");
    let bin = root.create().join("bin");
    let home = root.path().join("home");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    batch(
        &bin,
        "claude.cmd",
        &[
            "@echo off",
            "if \"%~1\"==\"--version\" goto version",
            "if \"%~1\"==\"auth\" goto auth",
            "exit /b 0",
            ":version",
            "echo claude 2.1.0",
            "exit /b 0",
            ":auth",
            "echo {\"loggedIn\": false}",
            "exit /b 0",
        ],
    );
    let roster = agent_roster_in(&Config::default(), std::slice::from_ref(&bin), Some(&home), STAND_IN_WITHIN);
    let claude = roster.iter().find(|entry| entry.id == "claude").expect("the card of Claude Code is on the list");
    assert!(claude.installed, "its .cmd is found by its name");
    assert_eq!(claude.version.as_deref(), Some("claude 2.1.0"));
    assert_eq!(claude.signed_in, "no", "what its own command says of the account");
    let codex = roster.iter().find(|entry| entry.id == "codex").expect("and the card of Codex");
    assert_eq!((codex.installed, codex.version.as_deref()), (false, None), "an agent that is not there has no version");
}

#[test]
fn the_list_reads_the_version_of_a_slow_shim_that_needs_four_seconds_to_say_it() {
    // The list is asked for as a person's `agent list` asks for it, with `VERSION_WITHIN`, and a plain program that took four seconds would be cut and
    // shown with no version: the stand-in has to be slower than that, or the test proves nothing.
    const { assert!(VERSION_WITHIN.as_secs() < 4, "a stand-in of four seconds must be slower than what a plain program is given") };
    let root = Scratch::new("probe-slow-shim");
    let bin = root.create().join("bin");
    let home = root.path().join("home");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    // The shim of Cursor Agent starts PowerShell before it starts the agent and takes over two seconds when it is warm. `ping` with five tries waits four, and
    // starts nothing else that a test would have to wait for.
    batch(&bin, "pi.cmd", &["@echo off", "if \"%~1\"==\"--version\" (", "ping -n 5 127.0.0.1 >nul", "echo pi 9.8.7", ")", "exit /b 0"]);
    let roster = agent_roster_with(&Config::default(), std::slice::from_ref(&bin), Some(&home), VERSION_WITHIN, None);
    let pi = roster.iter().find(|entry| entry.id == "pi").expect("the card of pi is on the list");
    assert!(pi.installed, "its .cmd is found by its name");
    assert_eq!(pi.version.as_deref(), Some("pi 9.8.7"), "a shim that answers in four seconds is read, and not shown as a version that is unknown");
}
