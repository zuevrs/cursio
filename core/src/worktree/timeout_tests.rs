//! `cursio worktree new NAME --wait --timeout SECS` reads the time before it makes anything: one that no clock can count (`1e30`) is
//! refused in words, where `Duration::from_secs_f64` made a panic of it.

use super::*;

#[test]
fn a_timeout_that_cannot_be_counted_is_refused_before_a_worktree_is_made() {
    let words: Vec<String> = ["plain", "--timeout", "1e30"].iter().map(|word| word.to_string()).collect();
    assert_eq!(new_task_in(&Config::default(), &words), Err("--timeout wants a number, not 1e30".to_string()));
}
