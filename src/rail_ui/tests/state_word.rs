//! The state of an agent at the right of the line that heads its card: a dot and ONE word in the word's own ink with nothing round them (`build_rail_card_inside_one_look`, his A992a;
//! it was a pill, `design58_rail_modern_look`, way A: a ground of the state's colour at a small share with the dot and the word on it, three signs for one fact). The word has to
//! read on the plain card as a word must, in every look of an agent and in both of Cursio's own schemes, it is never the text's own ink by itself where the state has a colour of
//! its own, and nothing is filled behind it.

use super::*;
use crate::theme::{Appearance, contrast};

const LOOKS: [Look; 5] = [Look::Working, Look::Waiting, Look::Done, Look::Error, Look::Idle];

#[test]
fn the_state_word_reads_on_the_card_at_4_5_to_1_in_its_own_ink() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        // MENDED to the new fact: the card is a part of the plate, which on a light look is the soft glass of words (`design::soft_glass`), a grey that the words are held on, and not paper.
        let card = design::soft_glass::soft_glass_for_words(&theme).fill;
        // The words that say a state are read at 4.5 to 1 (`look_rules`): `warn` for what waits, `ok` for what is done, `danger` for what failed, and the colour of work.
        for look in [Look::Working, Look::Waiting, Look::Done, Look::Error] {
            let word = word_tone(look, &theme);
            assert!(contrast(word, card) >= 4.5, "{appearance:?} {look:?}: the word is {:.2} to 1 on the card", contrast(word, card));
        }
        // What has a colour of its own does not say it in the text's ink: a state word that was white by itself would be one sign fewer.
        for look in [Look::Waiting, Look::Done, Look::Error] {
            assert_ne!(word_tone(look, &theme), theme.text, "{appearance:?} {look:?}: the word has its own ink");
        }
    }
}

#[test]
fn the_state_is_a_dot_and_a_word_with_no_ground_round_them() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        for look in LOOKS {
            let mut state = head::state(&agent(1, look), theme);
            let style = state.style().clone();
            assert!(style.background.is_none(), "{appearance:?} {look:?}: nothing is filled behind the state");
            assert_eq!(style.text.color, Some(word_tone(look, &theme)), "{appearance:?} {look:?}: the word is in `word_tone`, the ink that reads as text");
            // The corner of a capsule is gone with its ground.
            let corner = &style.corner_radii;
            assert!([corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left].iter().all(Option::is_none), "{appearance:?} {look:?}: no capsule");
        }
    }
}
