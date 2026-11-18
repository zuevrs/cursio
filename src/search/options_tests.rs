//! The two switches of the find bar as the search reads them (`Options`): capitals that count, and a query that is a regular expression, over a line
//! that wrapped, over the cells of a wide letter, and with nothing to look for when it does not parse.

use super::*;
use crate::lines::testing::{feed, terminal};
use alacritty_terminal::index::Column;

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

const CASE: Options = Options { case: true, regex: false };
const PATTERN: Options = Options { case: false, regex: true };
const BOTH: Options = Options { case: true, regex: true };

#[test]
fn capitals_count_only_when_asked() {
    let mut term = terminal(40, 5);
    feed(&mut term, "Error one\r\nerror two\r\nERROR three\r\n");
    assert_eq!(find_all_with(&term, "error", Options::default(), 100).matches.len(), 3, "as before the switch: a capital and its small letter alike");
    assert_eq!(find_all_with(&term, "error", CASE, 100).matches, vec![Match { start: at(1, 0), end: at(1, 4) }]);
    assert_eq!(find_all_with(&term, "Error", CASE, 100).matches, vec![Match { start: at(0, 0), end: at(0, 4) }]);
    assert!(find_all_with(&term, "eRRor", CASE, 100).matches.is_empty());
    assert_eq!(find_all(&term, "error", 100), find_all_with(&term, "error", Options::default(), 100), "the old way in is the default");
    let mut russian = terminal(40, 3);
    feed(&mut russian, "Привет, МИР, мир\r\n");
    assert_eq!(find_all_with(&russian, "мир", CASE, 10).matches, vec![Match { start: at(0, 13), end: at(0, 15) }], "a capital of another alphabet counts too");
    assert_eq!(find_all_with(&russian, "мир", Options::default(), 10).matches.len(), 2);
}

#[test]
fn a_regular_expression_is_read_over_the_whole_line_and_capitals_count_in_it_when_asked() {
    let mut term = terminal(40, 5);
    feed(&mut term, "Error one\r\nerror two\r\nERROR three\r\n");
    let both = vec![Match { start: at(0, 0), end: at(0, 8) }, Match { start: at(1, 0), end: at(1, 8) }];
    assert_eq!(find_all_with(&term, "error (one|two)", PATTERN, 100).matches, both);
    assert_eq!(find_all_with(&term, "error (one|two)", BOTH, 100).matches, vec![Match { start: at(1, 0), end: at(1, 8) }]);
    assert!(find_all_with(&term, "error (one|two)", Options::default(), 100).matches.is_empty(), "as plain letters the brackets are brackets");
    assert_eq!(find_all_with(&term, r"^\w+ t\w+$", PATTERN, 100).matches.len(), 2, "two and three: the ends of a line are `^` and `$`");
}

#[test]
fn a_regular_expression_finds_what_crosses_the_edge_of_a_wrapped_line_and_the_ends_of_the_line_are_not_the_rows() {
    let mut term = terminal(10, 4);
    feed(&mut term, "0123456789abcdef\r\n");
    assert_eq!(find_all_with(&term, r"8\d[a-c]", PATTERN, 10).matches, vec![Match { start: at(0, 8), end: at(1, 0) }]);
    assert_eq!(find_all_with(&term, "^0", PATTERN, 10).matches, vec![Match { start: at(0, 0), end: at(0, 0) }]);
    assert!(find_all_with(&term, "^a", PATTERN, 10).matches.is_empty(), "the second row of a line that wrapped is not the start of a line");
    assert_eq!(find_all_with(&term, "f$", PATTERN, 10).matches, vec![Match { start: at(1, 5), end: at(1, 5) }], "and the blanks that end the last row are not the line's end");
}

#[test]
fn a_regular_expression_that_does_not_parse_finds_nothing_and_says_so_and_a_plain_bracket_is_a_letter() {
    let mut term = terminal(30, 3);
    feed(&mut term, "f(x) [a-z] a{2,1}\r\n");
    for query in ["(", "[a-", "a{2,1}", "*", "(?P<x"] {
        let found = find_all_with(&term, query, PATTERN, 10);
        assert!(found.invalid && found.matches.is_empty() && !found.truncated, "{query}: {found:?}");
    }
    let plain = find_all_with(&term, "(", Options::default(), 10);
    assert!(!plain.invalid && plain.matches == vec![Match { start: at(0, 1), end: at(0, 1) }], "{plain:?}");
    assert!(!find_all_with(&term, "x", PATTERN, 10).invalid);
}

#[test]
fn a_match_of_no_letters_is_no_match_and_a_wide_letter_ends_on_its_second_cell() {
    let mut term = terminal(20, 3);
    feed(&mut term, "ab 世界世\r\n");
    assert!(find_all_with(&term, "x*", PATTERN, 10).matches.is_empty(), "the empty string is at every place, and is not shown at any");
    assert_eq!(find_all_with(&term, "世+", PATTERN, 10).matches, vec![Match { start: at(0, 3), end: at(0, 4) }, Match { start: at(0, 7), end: at(0, 8) }]);
    assert_eq!(find_all_with(&term, "世界", PATTERN, 10).matches, vec![Match { start: at(0, 3), end: at(0, 6) }]);
}

#[test]
fn the_current_match_stays_on_its_text_when_a_switch_is_turned() {
    let mut term = terminal(30, 4);
    feed(&mut term, "one error\r\ntwo ERROR\r\nthree error\r\n");
    let (found, current, anchor) = research_with(&mut term, "error", CASE, LIMIT, None, false, 0);
    assert_eq!((found.matches.len(), current), (2, Some(1)), "capitals count: the two small-letter ones, and the newest is the current one");
    let (found, current, _) = research_with(&mut term, "error", Options::default(), LIMIT, anchor, false, 0);
    assert_eq!((found.matches.len(), current), (3, Some(2)), "capitals do not count any more: three, and the current one is on the same text");
    let (found, current, _) = research_with(&mut term, "(", PATTERN, LIMIT, anchor, false, 0);
    assert!(found.invalid && current.is_none());
}
