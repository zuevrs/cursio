//! The pill that says how an agent stands, at the right of the line that heads its card (`design58_rail_modern_look`, way A): a dot and ONE word on a ground of the state's
//! colour at a small share. The word has to read on that ground as well as it read on the plain card, in every look of an agent and in both of Cursio's own schemes, and the
//! ground has to be told from the card it stands on: a pill that is not seen is no pill.

use super::*;
use crate::theme::{Appearance, contrast};

const LOOKS: [Look; 5] = [Look::Working, Look::Waiting, Look::Done, Look::Error, Look::Idle];

#[test]
fn the_word_on_the_pill_reads_as_well_as_it_did_on_the_card() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let card = design::fill(&theme, Tone::Floating);
        for look in LOOKS {
            let word = word_tone(look, &theme);
            let (plain, on_pill) = (contrast(word, card), contrast(word, head::pill_ground(look, &theme)));
            // The words that say a state are read at 4.5 to 1 (`look_rules`), and the pill may not take one below it; a word that never was (the faint one of an idle agent)
            // may lose no more than a third of a step to the ground of its pill.
            if plain >= 4.5 {
                assert!(on_pill >= 4.5, "{appearance:?} {look:?}: the word is {on_pill:.2} to 1 on the pill and was {plain:.2} on the card");
            } else {
                assert!(on_pill >= plain - 0.35, "{appearance:?} {look:?}: the word is {on_pill:.2} to 1 on the pill and was {plain:.2} on the card");
            }
        }
    }
}

#[test]
fn the_pill_is_told_from_the_card_it_stands_on() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let card = design::fill(&theme, Tone::Floating);
        for look in LOOKS {
            let pill = head::pill_ground(look, &theme);
            assert_ne!(pill, card, "{appearance:?} {look:?}: a pill with the ground of the card is no pill");
            // What wants something is plainly seen; the quiet state of an agent that has said nothing is only just.
            let least = if look == Look::Idle { 1.02 } else { 1.06 };
            assert!(contrast(pill, card) >= least, "{appearance:?} {look:?}: the pill is {:.3} to 1 from the card, {least} is the least", contrast(pill, card));
        }
    }
}
