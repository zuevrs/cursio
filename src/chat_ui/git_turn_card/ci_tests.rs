//! The words of the line of how checks ended (`b2073`, N18, `git_turn_card.rs`): what it says first, the rest in its quiet words for a pass and for a failure, and how
//! a failure of the one check there is reads.

use super::*;
use crate::chat::CiLine;

fn line(total: usize, failed: usize) -> CiLine {
    CiLine { root: "/w".into(), number: 37, sha: "8d5f74b".into(), total, failed, at: 0, hidden: false }
}

#[test]
fn a_pass_says_green_and_how_many_checks_there_were() {
    assert_eq!(ci_title(&line(14, 0)), "CI green");
    assert_eq!(ci_note(&line(14, 0)), "on #37 \u{b7} 14 checks \u{b7} at 8d5f74b");
    assert_eq!(ci_note(&line(1, 0)), "on #37 \u{b7} 1 check \u{b7} at 8d5f74b");
}

#[test]
fn a_failure_says_failing_and_how_many_of_how_many() {
    assert_eq!(ci_title(&line(14, 2)), "CI failing");
    assert_eq!(ci_note(&line(14, 2)), "on #37 \u{b7} 2 of 14 checks \u{b7} at 8d5f74b");
    assert_eq!(ci_note(&line(1, 1)), "on #37 \u{b7} 1 check \u{b7} at 8d5f74b", "of one check, `1 of 1 checks` is not said");
}
