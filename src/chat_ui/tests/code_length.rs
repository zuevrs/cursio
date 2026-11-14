//! What the head of a block of code says of its length: from `LENGTH_FROM` lines, the count (`41 lines`), and under it nothing, since the eye counts
//! eleven lines at a glance and a number there would be one more word in the head. The head itself, with the language before the count and the copy sign
//! after it, is `window_tests/code_length.rs`.

use super::*;

#[test]
fn a_block_of_twelve_lines_or_more_says_how_many_and_a_shorter_one_says_nothing() {
    assert_eq!(LENGTH_FROM, 12, "the first length that the head says");
    assert_eq!(length_words(0), None, "an empty block");
    assert_eq!(length_words(1), None);
    assert_eq!(length_words(11), None, "eleven lines are read at a glance");
    assert_eq!(length_words(12), Some("12 lines".to_string()), "the first that says it");
    assert_eq!(length_words(41), Some("41 lines".to_string()));
    assert_eq!(length_words(50_000), Some("50000 lines".to_string()), "a log that was pasted in says how long it is, though only the first lines are shown");
}

#[test]
fn the_count_is_of_all_the_lines_of_the_block_and_not_of_the_ones_that_are_shown() {
    let long: String = (0..CODE_FIRST + 40).map(|at| format!("line {at}\n")).collect();
    let plan = code_plan("", &long, 9_000, Theme::new(crate::theme::Appearance::Dark), 0);
    assert_eq!(plan.lines.len(), CODE_FIRST, "only the first lines are drawn");
    assert_eq!(length_words(plan.total), Some(format!("{} lines", CODE_FIRST + 40)), "and the head says all of them");
}
