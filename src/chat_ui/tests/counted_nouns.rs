//! A count of one is a singular, in English and in Russian (b4845): the lines of the Thread that count tools, places and calls were sentences with a hole in them and not counted
//! nouns (`tr_n!`), so one of each read `1 tools`, `… 1 more places` and `… and 1 more calls`, and a Russian count of 2, 5 or 21 had no form of its own number. The commas of the
//! big counts are `counts_in_thousands.rs`'s.

use super::*;
use crate::i18n::Lang;

/// `words` says `singular` and not `plural`: the noun that a count of one takes, and not the one of the rest.
fn says_one(words: &str, singular: &str, plural: &str) {
    assert!(words.contains(singular) && !words.contains(plural), "{words:?} says {singular:?}, and not {plural:?}");
}

#[test]
fn a_count_of_one_in_a_line_of_the_thread_is_a_singular_and_any_other_count_is_a_plural() {
    says_one(&rich::more_places_words(1), "1 more place", "places");
    says_one(&rich::more_places_words(2), "2 more places", "2 more place ");
    says_one(&rich::more_calls_words(1), "1 more call", "calls");
    says_one(&rich::more_calls_words(7), "7 more calls", "7 more call ");
    says_one(&rich::metrics_words(1, 1), "1 tool \u{b7} 1 token", "tools");
    says_one(&rich::metrics_words(1, 2), "1 tool \u{b7} 2 tokens", "1 tools");
    says_one(&rich::metrics_words(2, 1), "2 tools \u{b7} 1 token", "1 tokens");
    // None is a plural, as it is in the words of the window everywhere (`0 results`).
    says_one(&rich::more_places_words(0), "0 more places", "0 more place ");
}

#[test]
fn the_calls_that_are_left_out_of_a_card_are_counted_in_thousands_as_its_places_and_its_tokens_are() {
    assert!(rich::more_calls_words(1_234).contains("1,234 more calls"), "{}", rich::more_calls_words(1_234));
    assert!(rich::metrics_words(12, 3_400).contains("12 tools \u{b7} 3,400 tokens"), "{}", rich::metrics_words(12, 3_400));
}

#[test]
fn the_same_lines_take_the_form_of_the_russian_count_of_their_own_number() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // One, a few and many, and the numbers that end in one or in a few but are not (11, 12 and 14 are many).
    for (count, places) in [(1, "\u{2026} ещё 1 место"), (2, "\u{2026} ещё 2 места"), (5, "\u{2026} ещё 5 мест"), (21, "\u{2026} ещё 21 место"), (12, "\u{2026} ещё 12 мест")] {
        assert_eq!(rich::more_places_words(count), places);
    }
    for (count, calls) in [(1, "\u{2026} и ещё 1 вызов"), (3, "\u{2026} и ещё 3 вызова"), (11, "\u{2026} и ещё 11 вызовов")] {
        assert_eq!(rich::more_calls_words(count), calls);
    }
    assert_eq!(rich::metrics_words(1, 1), "1 инструмент \u{b7} 1 токен");
    assert_eq!(rich::metrics_words(2, 3), "2 инструмента \u{b7} 3 токена");
    // The form follows the last digits of the whole number, with its groups left out of it: 1 000 is many, 1 234 ends in four. Mended to the new fact: Russian sets the groups apart with a
    // no-break space (`diff::thousands`), where English has the comma.
    assert_eq!(rich::metrics_words(5, 1_000), "5 инструментов \u{b7} 1\u{a0}000 токенов");
    assert_eq!(rich::metrics_words(21, 1_234), "21 инструмент \u{b7} 1\u{a0}234 токена");
}
