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

/// The three steps of the fade say three different words in each language, and the first is not the word that the table keeps for a theme: `Light` was one text of two places, so that the track stood
/// in English in a Russian window. The steps keep the names that scripts press them by, whatever the words.
#[test]
fn the_three_steps_of_the_fade_say_three_words_of_their_own_in_english_and_in_russian() {
    use crate::config::{FADE_STEPS, FADE_WORDS};
    use crate::i18n::{self, Lang};
    assert_eq!(FADE_STEPS.map(|(name, _)| name), ["Light", "Medium", "Strong"], "the names of the steps are what `fade-amount-NAME` is pressed by");
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = crate::testkit::i18n::forced::speak(lang);
        let said: Vec<&str> = FADE_WORDS.into_iter().map(i18n::text).collect();
        let mut apart = said.clone();
        apart.sort_unstable();
        apart.dedup();
        assert_eq!(apart.len(), FADE_STEPS.len(), "{lang:?}: each step has a word of its own: {said:?}");
        assert!(!said.contains(&i18n::text("Light")), "{lang:?}: no step says the word of a theme: {said:?}");
        if lang == Lang::Ru {
            for (word, shown) in FADE_WORDS.iter().zip(&said) {
                assert!(shown.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter)), "{word:?} is said as {shown:?} in a Russian window");
            }
        }
    }
}
