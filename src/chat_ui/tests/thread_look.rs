//! The look of the Thread that the owner chose as Cursor's way (2026-10-20, `fix7_thread_look`, options A of `.par/ref/design5_thread_look/`):
//! the New line in the accent, a failure that is not drawn red, commands in plain grey words, and Cursor's room between rows. What the
//! window draws of it is `window_tests/thread_look.rs`; here is what has no window: the inks, the words and the numbers.

use super::*;
use crate::theme::contrast;

#[test]
fn the_new_line_is_the_accent_in_its_word_and_a_little_over_a_third_of_it_in_its_rule_and_the_word_is_read_in_every_scheme() {
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let (word, rule) = rows::new_line_inks(theme);
        let accent = theme.accent;
        assert_eq!((rule.h, rule.s, rule.l), (accent.h, accent.s, accent.l), "the rule is the accent, only see-through ({})", scheme.id);
        assert!((rule.a - 0.35).abs() < 0.001, "the rule has {:.3} of the accent, not a third and a bit ({})", rule.a, scheme.id);
        assert!(word == accent || word == theme.text, "the word is the accent, or the plain text where the accent cannot be read ({})", scheme.id);
        if word == accent {
            assert!(contrast(word, code_blocks::pane(theme)) >= code_blocks::READABLE, "the word in the accent is read on the pane ({})", scheme.id);
        }
    }
    // Cursio's own two looks read their accent on the pane, so the word is the accent itself there: that is the New line of the pictures.
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        assert_eq!(rows::new_line_inks(theme).0, theme.accent, "{appearance:?}: the word is the accent whole");
    }
}
