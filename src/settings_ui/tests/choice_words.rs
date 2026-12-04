//! The words of the choices that the Terminal page makes from tables of English (b4921): each word is kept by `tr_const!` and asked of the language's table as the page draws it, so a word with no
//! row there would stand in English in the middle of a Russian window.

use crate::config::{FocusBorderAnimation, FocusBorderColor, FocusBorderStrength, SCROLL_SPEED_STEPS};

#[test]
fn every_word_of_a_choice_that_is_made_from_a_table_has_a_russian_row() {
    let words: Vec<&'static str> = SCROLL_SPEED_STEPS
        .iter()
        .map(|(label, _)| *label)
        .chain(FocusBorderColor::ALL.map(|colour| colour.label()))
        .chain(FocusBorderStrength::ALL.map(|strength| strength.label()))
        .chain(FocusBorderAnimation::ALL.map(|animation| animation.label()))
        .collect();
    // The tables are what they are: five speeds, nine colours, three strengths and three animations.
    assert_eq!(words.len(), 5 + 9 + 3 + 3);
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for word in words {
        let said = crate::i18n::text(word);
        assert!(said.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter)), "{word:?} is said as {said:?} in a Russian window");
    }
}
