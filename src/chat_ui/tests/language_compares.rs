//! A word of the Thread that the code compares is compared as the window says it (b4851): the first word of the live line, which a thought that waits for the person is cut
//! to, is `Thinking` in English and its own word in another language, and a test of what the code spells would miss it. The other two places of the same fault are
//! `ask_card::record`'s and `workspace::pane_view`'s, tested where the words are made.

use super::*;
use crate::chat_ui::live_line::untitled_while_waiting;
use crate::i18n::Lang;

#[test]
fn the_thought_that_waits_for_the_person_is_said_without_its_title_in_the_words_of_the_window() {
    let titled = rows::thought_words(true, None, Some("Waiting for your response"));
    assert_eq!(titled, "Thinking \u{b7} Waiting for your response");
    assert_eq!(untitled_while_waiting(titled.clone(), true), "Thinking");
    assert_eq!(untitled_while_waiting(titled.clone(), false), titled, "a thought that does not wait keeps its title");
    assert_eq!(untitled_while_waiting("Planning next moves".into(), true), "Planning next moves", "words that are no thought's are as they were");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let titled = rows::thought_words(true, None, Some("Waiting for your response"));
    assert!(titled.starts_with("Размышляет"), "the thought is said in the words of the window: {titled:?}");
    assert_eq!(untitled_while_waiting(titled.clone(), true), "Размышляет", "its title goes in Russian too, and what stays is the Russian word");
    assert_eq!(untitled_while_waiting(titled.clone(), false), titled);
}
