//! A helper that is given up at its deadline ends what it started, and not only the program that it ran.
//!
//! Every helper that the app runs with a time to answer (a probe of an agent, the check of an Automation, the person's own status line, a list of sessions) runs a program that may start programs of its own.
//! The stand-in here does that and then waits for them for ever: it says its own number and the number of a sleeper that it started, and does not answer. Each helper is called with a short time, and
//! when it has come back both numbers must be gone, whichever program of the pair the helper ended first. A helper that kills the one that it ran and leaves the sleeper has an orphan for each call.
//!
//! The last test is a measurement and no check: it counts the files and the threads that the whole program holds before and after many calls of every helper, which says something only where nothing else
//! runs. It is made on request and in a program of its own (`testkit::measure`), and in an ordinary run of the tests it ends at once, saying `SKIPPED`; it is not `#[ignore]`d, because the number of tests
//! that are ignored only goes down. It takes about a minute (it is ended after five, more on a slow machine). Ask for it with:
//!
//! `CURSIO_MEASURE_HELPER_CHURN=1 cargo test --locked --release --features offscreen os_process::ends_at_deadline_tests::a_helper_that_gives_up_leaves_no_file_or_thread_of_this_program_behind -- --nocapture`
//!
//! It says `HELPER_CHURN` with the number of calls and the files and threads before and after them, and `ENDS_AT_DEADLINE` for each call. It asserts nothing: a helper that leaves a file or a thread for each
//! call shows as numbers that grow by the number of calls.

use super::*;
use crate::testkit::{measure, scratch, slack_for, stage};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The stand-in program: it writes its number in `leader` and the number of a sleeper in `kid` of `folder`, and waits for the sleeper. Its first run, which the system holds back for a program that
/// was never run, is made here and ends at once (the word in its environment), so that the time that a helper is given is not spent on it.
fn stand_in(folder: &Path) -> PathBuf {
    let text = format!("#!/bin/sh\n[ -n \"$STAND_IN_FIRST_RUN\" ] && exit 0\necho $$ > '{d}/leader'\nsleep 600 &\necho $! > '{d}/kid'\nwait\n", d = folder.display());
    let path = stage::executable(&folder.join("stand-in"), text);
    stage::first_run_with(&path, |command| {
        command.env("STAND_IN_FIRST_RUN", "1");
    });
    path
}

/// The same as a line for a shell.
fn stand_in_line(folder: &Path) -> String {
    format!("echo $$ > '{d}/leader'; sleep 600 & echo $! > '{d}/kid'; wait", d = folder.display())
}

/// The number that the stand-in wrote in `file`, if it has.
fn number(folder: &Path, file: &str) -> Option<Pid> {
    std::fs::read_to_string(folder.join(file)).ok()?.trim().parse().ok()
}

/// Whether the program that has the number is still running (a program that ended and is not waited for is not).
fn running(pid: Pid) -> bool {
    exists(pid) && !crate::procinfo::is_zombie(pid)
}

/// Says which of the two are left after `within` (more on a slow machine) and ends them, so that a helper that left them does not leave them for good.
fn left_after(name: &str, folder: &Path, within: Duration) -> Vec<&'static str> {
    let until = Instant::now() + slack_for(within);
    let mut left = Vec::new();
    loop {
        left.clear();
        for file in ["leader", "kid"] {
            if number(folder, file).is_some_and(running) {
                left.push(file);
            }
        }
        if left.is_empty() || Instant::now() >= until {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    for file in ["leader", "kid"] {
        if let Some(pid) = number(folder, file).filter(|pid| running(*pid)) {
            // SAFETY: the number was written by the stand-in of this test a moment ago and is its own; it is ended with the signal that cannot be ignored.
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
    }
    eprintln!("ENDS_AT_DEADLINE\t{name}\tleft={left:?}");
    left
}

/// How long each helper is given before it gives up.
const GIVEN: Duration = Duration::from_millis(700);

/// The helpers: a name, and a call of the helper with the stand-in and `GIVEN`.
#[allow(clippy::type_complexity)]
fn helpers() -> Vec<(&'static str, Box<dyn Fn(&Path)>)> {
    vec![
        (
            "catalogue::output_of_binary_within_up_to",
            Box::new(|folder: &Path| {
                let _ = crate::catalogue::output_of_binary_within_up_to(&stand_in(folder), &[], GIVEN, 4096);
            }),
        ),
        (
            "firstrun::run_within",
            Box::new(|folder: &Path| {
                let _ = crate::firstrun::run_within(&stand_in(folder), &[], GIVEN);
            }),
        ),
        (
            "models_probe::run_command",
            Box::new(|folder: &Path| {
                let _ = crate::models_probe::run_command(&stand_in(folder), &[], folder, GIVEN);
            }),
        ),
        (
            "sessions::codex::run_within",
            Box::new(|folder: &Path| {
                let _ = crate::sessions::codex::run_within(std::process::Command::new(stand_in(folder)), GIVEN);
            }),
        ),
        (
            "schedule_check::run",
            Box::new(|folder: &Path| {
                let _ = crate::schedule_check::run(&stand_in_line(folder), None, GIVEN);
            }),
        ),
        (
            "limits::run_original_within",
            Box::new(|folder: &Path| {
                let _ = crate::limits::run_original_within(&stand_in_line(folder), b"{}", GIVEN);
            }),
        ),
    ]
}

#[test]
fn a_helper_that_gives_up_at_its_deadline_ends_the_programs_that_its_program_started() {
    let mut failed = Vec::new();
    for (name, call) in helpers() {
        let folder = scratch::fresh("ends-at-deadline");
        let began = Instant::now();
        call(&folder);
        let took = began.elapsed();
        eprintln!("ENDS_AT_DEADLINE_TOOK\t{name}\t{took:?}");
        let left = left_after(name, &folder, Duration::from_secs(3));
        if !left.is_empty() {
            failed.push(format!("{name}: {left:?} still running after the call came back"));
        }
    }
    assert!(failed.is_empty(), "helpers that left programs running at their deadline:\n{}", failed.join("\n"));
}

/// The variable that asks for the measurement of the last test.
const CHURN: &str = "CURSIO_MEASURE_HELPER_CHURN";

#[test]
fn a_helper_that_gives_up_leaves_no_file_or_thread_of_this_program_behind() {
    if !measure::alone(CHURN, Duration::from_secs(300)) {
        return;
    }
    let calls = helpers();
    // One call of each first, so that what a helper keeps for its first call (a lock, a name) is not counted as growth.
    for (name, call) in &calls {
        let folder = scratch::fresh("ends-at-deadline-count");
        call(&folder);
        left_after(name, &folder, Duration::from_secs(3));
    }
    std::thread::sleep(slack_for(Duration::from_secs(1)));
    let before = crate::testkit::process_counts::counts();
    for _ in 0..8 {
        for (name, call) in &calls {
            let folder = scratch::fresh("ends-at-deadline-count");
            call(&folder);
            left_after(name, &folder, Duration::from_secs(3));
        }
    }
    std::thread::sleep(slack_for(Duration::from_secs(3)));
    let after = crate::testkit::process_counts::counts();
    eprintln!("HELPER_CHURN\tcalls={}\tfiles_before={}\tfiles_after={}\tthreads_before={}\tthreads_after={}", 8 * calls.len(), before.0, after.0, before.1, after.1);
}
