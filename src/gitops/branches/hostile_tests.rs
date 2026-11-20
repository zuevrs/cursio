//! The lines that `cursio git branches` prints hold the subject of a commit, which is a stranger's words: a mark in it that a terminal acts on (a colour,
//! a title, a clearing of the screen) is not carried to the terminal, and the subject stays the one line it is printed in.

use super::*;

fn offered(subject: &str) -> Cleanup {
    let branch = Candidate { name: "fix-login".to_string(), oid: "a".repeat(40), subject: subject.to_string(), time: 1_700_000_000, merged: true, gone: false, upstream: None };
    Cleanup { default: Some("main".to_string()), candidates: vec![branch], left_alone: Vec::new() }
}

#[test]
fn the_subject_of_a_branch_is_one_line_with_nothing_in_it_that_a_terminal_acts_on() {
    for subject in ["\u{1b}[2Jgone", "\u{1b}]0;a title\u{7}after", "two\rlines\nof it", "a bell\u{7}", "a nul\0byte", "a csi\u{9b}31m", "a\ttab"] {
        let text = cleanup_text(&offered(subject));
        assert_eq!(text.matches('\n').count(), 1, "{subject:?} made more than the one line: {text:?}");
        let line = text.trim_end_matches('\n');
        assert!(line.starts_with("fix-login  (merged)  "), "{line:?}");
        assert!(!line.chars().any(char::is_control), "{subject:?} reached the terminal as it is: {line:?}");
    }
}

#[test]
fn a_subject_of_plain_words_is_printed_as_it_is() {
    let words = "Fix the login of \u{43f}\u{440}\u{43e}\u{444}\u{438}\u{43b}\u{44f} \u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
    assert_eq!(cleanup_text(&offered(words)), format!("fix-login  (merged)  {words}\n"));
}
