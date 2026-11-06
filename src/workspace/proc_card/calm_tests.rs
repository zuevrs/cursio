//! The words of the card of a pane's programs in the recipes of the calm way (`design11_cards`): a word that is a button has nothing round it
//! until it is pointed at, and the one press that does what a question asked is the one that is filled. The head and the rows of the card
//! are read in a window (`proc_card_calm_window_tests`).

use super::*;
use crate::theme::Appearance;
use gpui_kit::Fill;

#[test]
fn a_word_has_nothing_round_it_at_rest_and_the_press_that_answers_a_question_has_the_colour_of_danger() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        for (label, ink) in [("Stop", theme.text), ("Stop anyway", theme.danger), ("Cancel", theme.text)] {
            let mut word = word_button("word", label, ink, theme);
            assert!(word.style().background.is_none(), "{appearance:?}: {label} is a word, with nothing round it until it is pointed at");
        }
        let mut confirm = confirm_button("confirm", "Stop", theme);
        assert_eq!(confirm.style().background, Some(Fill::from(theme.danger)), "{appearance:?}: the press that answers the question is filled");
    }
}
