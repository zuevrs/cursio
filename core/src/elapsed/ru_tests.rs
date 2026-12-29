//! Time in a Russian window. Every spelling of it goes through the table, so a place that says `2h ago` in a Russian window is a place that kept its own words. This pins that no English letter
//! is left in any of them, that the ladder keeps its shape (a number and its unit with no space between, the second unit after one space) and that the decimal point is the comma of Russian;
//! the letters of the units themselves are the table's.

use super::*;
use crate::i18n::{self, Lang};

/// A moment of every kind of the ladder: the edges of each unit and a very old one.
const MOMENTS: [u64; 22] = [
    0,
    1,
    59,
    60,
    119,
    3_599,
    3_600,
    3_900,
    HOUR * 2 + 1_800,
    86_399,
    86_400,
    129_600,
    172_800,
    13 * DAY,
    14 * DAY,
    59 * DAY,
    60 * DAY,
    364 * DAY,
    365 * DAY,
    800 * DAY,
    31 * DAY + 2 * HOUR,
    u64::MAX,
];

fn english_left(said: &str) -> bool {
    said.chars().any(|c| c.is_ascii_alphabetic())
}

#[test]
fn no_spelling_of_time_keeps_an_english_letter_in_a_russian_window() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    for secs in MOMENTS {
        for (which, said) in [("span", span(secs)), ("span_fine", span_fine(secs)), ("ago", ago(secs)), ("short", short(secs)), ("took", took(Duration::from_secs(secs)))] {
            assert!(!said.is_empty() && !english_left(&said), "{which} of {secs} s: {said}");
        }
    }
    for millis_ago in [0_u64, 300, 999, 1_250, 2_340, 9_940, 59_000, 134_000] {
        let said = took(Duration::from_millis(millis_ago));
        assert!(!english_left(&said), "took {millis_ago} ms: {said}");
    }
    assert!(!english_left(&millis(530)));
}

#[test]
fn the_ladder_keeps_its_shape_in_russian_a_number_and_its_unit_with_no_space() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    for secs in MOMENTS {
        for said in [span(secs), short(secs)] {
            assert!(!said.contains(' ') && said.chars().next().is_some_and(|first| first.is_ascii_digit()), "{said} for {secs} s");
        }
    }
    assert_eq!(span_fine(3_900).split(' ').count(), 2, "an hour and five minutes has its second unit after one space");
    assert_eq!(span_fine(7_200).split(' ').count(), 1, "an even hour has none");
    let said_ago = ago(5 * 60);
    assert!(said_ago.starts_with(&span(5 * 60)) && said_ago.len() > span(5 * 60).len(), "the unit of a time ago is the unit of the span, and a word follows it: {said_ago}");
}

#[test]
fn the_tenth_of_a_second_is_written_with_the_decimal_mark_of_the_language() {
    assert_eq!(took(Duration::from_millis(2_340)), "2.3s");
    let _speaking = i18n::forced::speak(Lang::Ru);
    let said = took(Duration::from_millis(2_340));
    assert!(said.starts_with("2,3") && !said.contains('.'), "{said}");
    assert!(took(Duration::from_secs(5)).starts_with('5') && !took(Duration::from_secs(5)).contains(','), "a whole second has no tenth to say");
}
