//! What is kept of what `omp config` said on its error output, for the message that a person is told: the end of it, which is where an error says what it is, cut
//! between whole clusters.

use super::*;

#[test]
fn the_end_of_what_omp_said_is_kept_from_the_start_of_a_cluster() {
    // Two accents on every letter, and one letter to end it: a cut that counts bytes falls between a letter and its first accent.
    let said = format!("{}z", "e\u{301}\u{302}".repeat(200));
    let kept = tail_stderr(&said);
    assert!(kept.starts_with('e'), "the message begins with a mark that has no letter: {kept:?}");
    assert!(kept.ends_with('z'));
}

#[test]
fn a_message_that_is_short_is_kept_whole_and_a_long_one_loses_the_part_of_a_line_that_the_cut_fell_in() {
    assert_eq!(tail_stderr("  short  "), "short");
    assert_eq!(tail_stderr(""), "omp config exited with an error");
    let lines = (0..60).map(|number| format!("line {number:02} of what went wrong")).collect::<Vec<_>>().join("\n");
    let kept = tail_stderr(&lines);
    assert!(kept.ends_with("line 59 of what went wrong"), "{kept}");
    assert!(kept.starts_with("line "), "{kept}");
    assert!(kept.len() <= MOST_STDERR, "{} bytes", kept.len());
}
