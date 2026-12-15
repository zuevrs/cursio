//! A read that is given a time (`disk::read_within`, which `ask_git` asks of git): when the time is up the call is over, and not when the program is done. On Windows the
//! program that `git` names is a launcher that starts the git and waits for it, so that ending the launcher ends no more than the launcher, and what it started goes on
//! holding the pipe that the words come through.

use super::read_within;
use std::process::Command;
use std::time::{Duration, Instant};

/// A program of the system's own shell that runs `line`.
fn the_shell_runs(line: &str) -> Command {
    #[cfg(windows)]
    {
        let mut command = Command::new("cmd.exe");
        command.args(["/c", line]);
        command
    }
    #[cfg(not(windows))]
    {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", line]);
        command
    }
}

#[test]
fn a_program_that_is_not_done_in_its_time_is_given_up_on_and_what_it_started_is_not_waited_for() {
    // The shell starts a slow program that says something while it runs (so that it holds the pipe) and waits for it, as the launcher of git does: twelve seconds.
    let mut launcher = if cfg!(windows) { the_shell_runs("ping -n 13 127.0.0.1") } else { the_shell_runs("sleep 12; echo late") };
    let began = Instant::now();
    let said = read_within(&mut launcher, Duration::from_millis(500));
    let took = began.elapsed();
    assert_eq!(said, Err("git did not say".to_string()));
    // A call that waited for the pipe to be let go was still there when the twelve seconds were over.
    assert!(took < crate::testkit::slack_below(Duration::from_secs(6), Duration::from_secs(11)), "the call went on for {took:?}");
}

#[test]
fn a_program_that_is_done_in_its_time_gives_what_it_said_and_one_that_failed_gives_nothing() {
    let patience = crate::testkit::slack_for(Duration::from_secs(20));
    // `read_within` says too whether what git said was more than is kept: this is not.
    let (said, cut) = read_within(&mut the_shell_runs("echo hi"), patience).unwrap();
    assert_eq!((String::from_utf8_lossy(&said).trim(), cut), ("hi", false));
    assert_eq!(read_within(&mut the_shell_runs("exit 3"), patience), Err("git did not say".to_string()));
}
