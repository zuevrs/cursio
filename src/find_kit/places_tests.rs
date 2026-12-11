//! Where a text says the words, for lighting them (`Matcher::places`): the places of `spans`, in the offsets of the whole text.

use super::*;
use std::ops::Range;

const PLAIN: Options = Options { case: false, word: false, regex: false };

fn places(query: &str, text: &str) -> Vec<Range<usize>> {
    Matcher::new(query, PLAIN).places(text)
}

#[test]
fn the_places_of_a_text_of_several_lines_are_in_the_offsets_of_the_whole_text() {
    assert_eq!(places("foo", "foo bar foo\nno\nfoo"), vec![0..3, 8..11, 15..18]);
}

#[test]
fn the_places_are_those_of_spans_where_the_words_have_places() {
    let text = "Foo FOO foo\nbar";
    assert_eq!(places("foo", text), Matcher::new("foo", PLAIN).spans(text));
}

#[test]
fn words_that_are_not_asked_or_not_said_have_no_place() {
    assert!(places("", "foo").is_empty());
    assert!(places("zzz", "foo\nbar").is_empty());
}
