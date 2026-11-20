//! A build that is over leaves nothing that holds its pipes, and one that is ended at its budget takes what it started with it. The readers of the two pipes end when
//! the last program that has them is gone, so a build that ends while a program it started is still running, or that is ended with one under it, is waited on for
//! as long as that program lives, and the five minutes that a build is given are no limit (the host builds from the thread that supervises every plugin).

use super::*;
use crate::testkit::scratch::Scratch;

/// A stand-in build: `cmd /c` on Windows and `sh -c` elsewhere, each with its own line.
fn build_of(windows: &str, unix: &str) -> Vec<String> {
    if cfg!(windows) {
        ["cmd", "/d", "/c", windows].iter().map(|word| word.to_string()).collect()
    } else {
        ["sh", "-c", unix].iter().map(|word| word.to_string()).collect()
    }
}

/// How long the program that a build of these tests leaves, or waits for, lives: twelve seconds.
const PROGRAM_LIVES: Duration = Duration::from_secs(12);

/// The most that a build of these tests may take before it is told that it waited for what it should not have. A slow machine stretches it, but never up to the life of the program
/// that tells a build that waited for it from one that did not (`slack_below`).
const WAITED_TOO_LONG: Duration = Duration::from_secs(8);

#[test]
fn a_build_that_ends_while_a_program_it_started_still_holds_its_pipes_is_not_waited_on_for_that_program() {
    let scratch = Scratch::new("plugin-build-holds-pipes");
    let plugin_dir = scratch.create().join("plugin");
    fs::create_dir_all(&plugin_dir).unwrap();
    // The build ends at once and leaves a program that lives for twelve seconds and has the pipes of the build (`start /b` is how a batch file leaves one).
    let words = build_of("start /b ping -n 13 127.0.0.1 > nul", "sleep 12 & exit 0");
    let budgets = Budgets { build_timeout: Duration::from_secs(60), kill_grace: Duration::from_millis(100), ..Budgets::default() };
    let started = Instant::now();
    let built = build_plugin_dir("demo", &plugin_dir, &scratch.path().join("data"), Some(&words), None, &budgets).expect("the build runs");
    let took = started.elapsed();
    let bound = crate::testkit::slack_below(WAITED_TOO_LONG, PROGRAM_LIVES);
    assert!(built.status.ok && !built.timed_out && built.exit_code == 0, "the build itself ended well: {}", built.stdout_summary);
    assert!(took < bound, "the build was waited on for the program that it left, {took:?}");
}

#[test]
fn a_build_that_is_ended_at_its_budget_takes_what_it_started_with_it() {
    let scratch = Scratch::new("plugin-build-ends-the-tree");
    let plugin_dir = scratch.create().join("plugin");
    fs::create_dir_all(&plugin_dir).unwrap();
    // The build waits for a program that lives for twelve seconds and has the pipes of the build; the budget is shorter.
    let words = build_of("ping -n 13 127.0.0.1 > nul & echo done", "sleep 12; echo done");
    let budgets = Budgets { build_timeout: Duration::from_millis(300), kill_grace: Duration::from_millis(100), ..Budgets::default() };
    let started = Instant::now();
    let built = build_plugin_dir("demo", &plugin_dir, &scratch.path().join("data"), Some(&words), None, &budgets).expect("the build runs");
    let took = started.elapsed();
    let bound = crate::testkit::slack_below(WAITED_TOO_LONG, PROGRAM_LIVES);
    assert!(built.timed_out && built.exit_code == 124, "the build was ended at its budget: {}", built.stdout_summary);
    assert!(took < bound, "the program that the build had started lived on, and the build was waited on for it, {took:?}");
}
