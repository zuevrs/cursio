//! How long an agent has been as it is, in the language of the window: the age under a minute is a word of the table like the ages after it, so a Russian window has no English letter in any.

use super::*;
use crate::i18n::Lang;

#[test]
fn the_age_of_a_row_says_under_a_minute_in_english_and_then_the_ladder() {
    assert_eq!((age(0), age(59), age(60), age(7_200)), ("<1m".to_string(), "<1m".to_string(), "1m".to_string(), "2h".to_string()));
}

#[test]
fn the_age_of_a_row_keeps_no_english_letter_in_a_russian_window() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for held in [0, 1, 59, 60, 300, 3_600, 7_200, 86_400, 3 * 86_400] {
        let said = age(held);
        assert!(!said.chars().any(|letter| letter.is_ascii_alphabetic()), "{held} s: {said}");
    }
    assert_eq!(age(30), "<1мин", "a row that nothing redraws is never wrong by more than the minute it says");
}
