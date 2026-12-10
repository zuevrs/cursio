//! A pattern that is asked of a text of many lines: an answer, or the lines that a call printed in one piece. The marks for the start and the end of a line are those of every line of it.

use super::*;

const PATTERN: Options = Options { case: false, word: false, regex: true };

#[test]
fn the_start_and_the_end_of_a_line_in_a_pattern_are_those_of_every_line_of_a_text() {
    let text = "first line\nsecond line\nthird";
    let says = |query: &str| Matcher::new(query, PATTERN).says(text);
    assert!(says("^second"), "a line of the text begins with it");
    assert!(says("line$"), "a line of the text ends with it");
    assert!(says("^third$"), "a line of the text is only that");
    assert!(!says("^line"), "a word in the middle of a line is not at its start");
    assert!(!says("second$"), "nor at its end");
    assert!(!says("first.second"), "a dot is no line break");
    assert_eq!(Matcher::new(r"^\w+", PATTERN).spans(text), vec![0..5, 11..17, 23..28], "each line gives its first word");
}
