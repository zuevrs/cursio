//! The line under the row of Cursio on the Updates page for a look that could not reach GitHub: the reason alone, with a capital, in the words of the window (the sentence is English where it is
//! made, `update_check::now::said`).

use super::*;
use crate::i18n::Lang;
use crate::testkit::i18n::forced;
use updates_page::offline_reason;

#[test]
fn the_reason_under_an_offline_row_has_a_capital_and_the_words_of_the_window() {
    let sentence = "Could not reach GitHub: the connection was refused";
    assert_eq!(offline_reason(sentence), "The connection was refused");
    assert_eq!(offline_reason("Could not reach GitHub"), "Could not reach GitHub", "a sentence with no reason is said whole");
    let in_russian = |text: &str| text.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter));
    let _speaking = forced::speak(Lang::Ru);
    let said = offline_reason(sentence);
    assert!(in_russian(&said) && said.chars().next().is_some_and(char::is_uppercase), "{said:?}");
    assert!(in_russian(&offline_reason("Could not reach GitHub")));
}

#[test]
fn the_line_under_an_offline_row_for_no_network_is_the_whole_sentence_in_the_words_of_the_window() {
    let sentence = crate::update_check::now::NO_NETWORK;
    assert_eq!(offline_reason(sentence), sentence, "the colon ends its own first words, so there is no reason to cut out");
    let _speaking = forced::speak(Lang::Ru);
    let said = offline_reason(sentence);
    assert!(said.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter)), "{said:?}");
}
