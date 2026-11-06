//! The letter of a row of an ask card is read in every look (`build155_thread_holds_from_tern`, C6; Tern 0.9.12: its key hints were too faint in
//! two looks). A letter is words, so it is read at 4.5 to 1 on the cap that holds it, picked or not. The faintest grey of nine dark looks (Cursio
//! Dark, Monokai, Material, Dracula and five more) read 4.35 to 1 to 4.48 to 1 there; `ask_card::letter_colours` moves it towards the text as far
//! as it takes and leaves it where it already reads. The other key caps of the window are held in `theme/keycap_tests.rs`: those are drawn from
//! the tones of the look, which that folder can reach, and this letter from a step of the text over the card, which only the Thread knows.

use super::*;
use crate::chat_ui::ask_card::letter_colours;

#[test]
fn the_letter_of_a_row_reads_in_every_look() {
    let mut misses = String::new();
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        for picked in [false, true] {
            let (ink, fill) = letter_colours(theme, picked);
            let got = contrast(over(ink, fill), fill);
            if got < READABLE {
                misses.push_str(&format!("{:<18} {}: {got:.2}:1 (least {READABLE})\n", scheme.name, if picked { "picked" } else { "not picked" }));
            }
        }
    }
    assert!(misses.is_empty(), "the letter of a row of a card cannot be read (look, state, contrast):\n{misses}");
}

#[test]
fn a_look_whose_grey_reads_on_the_cap_keeps_its_grey() {
    // Cursio Light read 4.5 to 1 there before the mend: what is drawn is its own faint grey, laid on the cap, and no other.
    let theme = Theme::new(Appearance::Light);
    let (ink, fill) = letter_colours(theme, false);
    assert_eq!(ink, over(theme.text_faint, fill), "the grey of a look that reads is not touched");
    // A dark look that did not read has its grey moved off its own, towards the text and no further than the text.
    let dark = Theme::new(Appearance::Dark);
    let (moved, cap) = letter_colours(dark, false);
    assert_ne!(moved, over(dark.text_faint, cap), "Cursio Dark read 4.36 to 1: its grey is moved");
    assert!(contrast(moved, cap) < contrast(dark.text, cap), "and it is still the quiet letter, fainter than the text itself");
}
