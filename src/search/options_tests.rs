//! The three switches of the find bar as the search reads them (`Options`): capitals that count, a match that stands by itself, and a query that is a
//! regular expression, over a line that wrapped, over the cells of a wide letter, and with nothing to look for when it does not parse.

use super::*;
use crate::lines::testing::{feed, terminal};
use alacritty_terminal::index::Column;

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

const CASE: Options = Options { case: true, word: false, regex: false };
const PATTERN: Options = Options { case: false, word: false, regex: true };
const BOTH: Options = Options { case: true, word: false, regex: true };
const WORD: Options = Options { case: false, word: true, regex: false };
const WORD_AND_CASE: Options = Options { case: true, word: true, regex: false };
const WORD_PATTERN: Options = Options { case: false, word: true, regex: true };

#[test]
fn a_whole_word_is_found_where_it_stands_by_itself_and_not_inside_a_longer_word() {
    let mut term = terminal(40, 5);
    feed(&mut term, "cat cats concat cat_x (cat) CAT\r\n");
    assert_eq!(find_all_with(&term, "cat", Options::default(), 100).matches.len(), 6, "as before the switch: inside a word too");
    let hits = |found: Found| found.matches.iter().map(|hit| (hit.start.column.0, hit.end.column.0)).collect::<Vec<_>>();
    assert_eq!(hits(find_all_with(&term, "cat", WORD, 100)), vec![(0, 2), (23, 25), (28, 30)], "not cats, concat or cat_x: a letter, a digit and an underscore are of a word");
    assert_eq!(hits(find_all_with(&term, "cat", WORD_AND_CASE, 100)), vec![(0, 2), (23, 25)], "and capitals count when they are asked to");
    assert_eq!(hits(find_all_with(&term, "cats", WORD, 100)), vec![(4, 7)]);
    assert!(find_all_with(&term, "ca", WORD, 100).matches.is_empty(), "the start of a word is no word");
    let mut dots = terminal(40, 3);
    feed(&mut dots, "foo.bar foobar x(cat)y\r\n");
    assert_eq!(hits(find_all_with(&dots, "foo.", WORD, 100)), vec![(0, 3)], "a match that ends in a mark ends a word there: as an editor reads it");
    assert_eq!(hits(find_all_with(&dots, "(cat)", WORD, 100)), vec![(16, 20)], "and one that begins and ends in marks needs no gap beside it");
}

#[test]
fn a_whole_word_is_found_over_the_edge_of_a_wrapped_line_and_as_a_pattern() {
    let mut term = terminal(10, 4);
    feed(&mut term, "01234567 cat dogs\r\n");
    assert_eq!(find_all_with(&term, "cat", WORD, 10).matches, vec![Match { start: at(0, 9), end: at(1, 1) }], "the word that wrapped is one word");
    assert!(find_all_with(&term, "dog", WORD, 10).matches.is_empty(), "the letter after it is `s`");
    assert_eq!(find_all_with(&term, "dogs", WORD, 10).matches, vec![Match { start: at(1, 3), end: at(1, 6) }], "and the blanks after a row are no part of a word");
    assert_eq!(find_all_with(&term, "ca.", WORD_PATTERN, 10).matches, vec![Match { start: at(0, 9), end: at(1, 1) }]);
    assert!(find_all_with(&term, "do.", WORD_PATTERN, 10).matches.is_empty(), "the pattern stands by itself too: `dog` is not the whole of `dogs`");
    assert_eq!(find_all_with(&term, "d.gs", WORD_PATTERN, 10).matches, vec![Match { start: at(1, 3), end: at(1, 6) }], "and `dogs` is");
    let mut cats = terminal(20, 3);
    feed(&mut cats, "cat cats\r\n");
    assert_eq!(find_all_with(&cats, "cat", WORD_PATTERN, 10).matches, vec![Match { start: at(0, 0), end: at(0, 2) }]);
    assert!(find_all_with(&cats, "(", WORD_PATTERN, 10).invalid, "a pattern that does not parse says so, with the switch or without it");
}

#[test]
fn a_pattern_with_no_letter_at_its_edge_is_a_whole_word_only_where_what_it_matched_stands_by_itself() {
    let mut term = terminal(30, 3);
    feed(&mut term, "abc123def 456 x7\r\n");
    let hits = |found: Found| found.matches.iter().map(|hit| (hit.start.column.0, hit.end.column.0)).collect::<Vec<_>>();
    assert_eq!(hits(find_all_with(&term, r"\d+", PATTERN, 100)), vec![(3, 5), (10, 12), (15, 15)], "as a pattern alone: the digits inside a word too");
    assert_eq!(hits(find_all_with(&term, r"\d+", WORD_PATTERN, 100)), vec![(10, 12)], "with the switch: only the digits of a word of their own");
}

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
