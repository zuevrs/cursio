//! Where in a text the words stand (`Matcher::spans`, b3573): the places that a row of a change lights when its line says them. The rule of what counts as a
//! match is the one of `Matcher::says`, so every text that says the words has a place, and the places are in order, none inside another, on the edges
//! of letters.

use super::*;
use std::ops::Range;

const CASE: Options = Options { case: true, word: false, regex: false };
const WORD: Options = Options { case: false, word: true, regex: false };
const PATTERN: Options = Options { case: false, word: false, regex: true };
const PLAIN: Options = Options { case: false, word: false, regex: false };

fn spans(query: &str, options: Options, text: &str) -> Vec<Range<usize>> {
    Matcher::new(query, options).spans(text)
}

#[test]
fn every_place_of_the_words_is_given_in_order() {
    assert_eq!(spans("foo", PLAIN, "foo bar foo"), vec![0..3, 8..11]);
    // A capital and its small letter are alike unless the switch says otherwise.
    assert_eq!(spans("foo", PLAIN, "Foo FOO foo"), vec![0..3, 4..7, 8..11]);
    assert_eq!(spans("foo", CASE, "Foo FOO foo"), vec![8..11]);
    // The places of one text do not overlap: `aa` in `aaa` is one place and what is left of it is none.
    assert_eq!(spans("aa", PLAIN, "aaa"), vec![0..2]);
    assert_eq!(spans("aa", CASE, "aaaa"), vec![0..2, 2..4]);
}

#[test]
fn words_that_are_not_asked_or_do_not_parse_stand_nowhere() {
    assert!(spans("", PLAIN, "foo").is_empty());
    assert!(spans("(", PATTERN, "foo(").is_empty());
    assert!(spans("zzz", PLAIN, "foo").is_empty());
}

#[test]
fn a_whole_word_is_a_place_only_where_it_stands_by_itself() {
    assert_eq!(spans("foo", WORD, "foo foobar _foo foo."), vec![0..3, 16..19]);
    assert!(spans("foo", WORD, "foobar").is_empty());
}

#[test]
fn a_pattern_gives_what_it_matches_and_never_an_empty_place() {
    assert_eq!(spans(r"\d+", PATTERN, "a1 b22 c"), vec![1..2, 4..6]);
    assert!(spans("x*", PATTERN, "abc").is_empty(), "a match with no letter in it is no match");
    // With the switch for a whole word a pattern is read as it is for the Terminal and the Thread: where it stands by itself.
    let whole = Options { case: false, word: true, regex: true };
    assert_eq!(spans("fo+", whole, "foo fooz"), vec![0..3]);
}

#[test]
fn the_places_are_on_the_edges_of_letters_in_text_that_is_not_ascii() {
    let text = "Привет мир, ПРИВЕТ";
    let found = spans("привет", PLAIN, text);
    assert_eq!(found.len(), 2, "{found:?}");
    for place in &found {
        assert!(text.is_char_boundary(place.start) && text.is_char_boundary(place.end), "{place:?}");
    }
    assert_eq!(&text[found[0].clone()], "Привет");
    assert_eq!(&text[found[1].clone()], "ПРИВЕТ");
    // A letter of two bytes before the words moves the place by two bytes and not by one.
    assert_eq!(spans("b", PLAIN, "éb"), vec![2..3]);
}

#[test]
fn a_text_that_says_the_words_has_a_place_for_them() {
    let table = [
        ("foo", PLAIN, "xFOOx"),
        ("foo", CASE, "afoo"),
        ("foo", WORD, "(foo)"),
        ("o+", PATTERN, "foo"),
        ("ВЕТ", PLAIN, "привет"),
    ];
    for (query, options, text) in table {
        let matcher = Matcher::new(query, options);
        assert!(matcher.says(text), "{query:?} in {text:?}");
        let found = matcher.spans(text);
        assert!(!found.is_empty(), "{query:?} in {text:?}: says it and gives no place");
        for place in &found {
            assert!(text.is_char_boundary(place.start) && text.is_char_boundary(place.end), "{place:?} in {text:?}");
        }
    }
}
