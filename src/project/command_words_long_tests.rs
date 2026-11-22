//! The line that a shell was given can be as long as the system keeps one (`sh -c LINE`, read back from its list of processes): the words that go into a folder or `exec` before
//! the program are passed one by one, so that a line of a hundred thousand of them is read in a moment and not in as many moves of what is left of it.

use super::*;
use std::time::{Duration, Instant};

/// `first_command` of `line` is `said`, and it took no more than a moment to say it.
fn within_a_moment(line: &str, said: &[&str]) {
    let started = Instant::now();
    let first = first_command(line);
    let took = started.elapsed();
    assert_eq!(first, said, "a line of {} bytes", line.len());
    assert!(took < crate::testkit::slack_for(Duration::from_secs(2)), "a line of {} bytes took {took:?}", line.len());
}

#[test]
fn an_exec_that_is_said_again_and_again_is_passed_in_a_moment() {
    within_a_moment(&"exec ".repeat(200_000), &[]);
    within_a_moment(&format!("{}make", "exec ".repeat(200_000)), &["make"]);
}

#[test]
fn a_folder_that_is_gone_into_again_and_again_is_passed_in_a_moment() {
    within_a_moment(&"cd a; ".repeat(100_000), &[]);
    within_a_moment(&format!("{}make all", "cd a && ".repeat(100_000)), &["make", "all"]);
    within_a_moment(&format!("{}cargo build", "exec cd a; ".repeat(50_000)), &["cargo", "build"]);
}
