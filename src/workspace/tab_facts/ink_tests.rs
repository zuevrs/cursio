//! The ink of the words of a fact. `tone_ink` is the one place that turns the tone of a line into a colour, for the pieces of a line of facts under
//! a tab in the sidebar, the rows of the card of a tab, the rows of its programs and the line of how the tab stands. What waits for the person is in
//! `warn`, which is read at 4.5 to 1, and not in `waiting`, which is the colour of a dot and is made to be seen at 3 to 1: in Cursio Light it read
//! 3.4 to 3.8 on the sidebar and the card.

use super::*;
use crate::theme::{Appearance, contrast, over, schemes, to_hsla};

/// What a word is read at (WCAG 1.4.3).
const WORDS: f32 = 4.5;

#[test]
fn what_waits_and_what_changed_are_in_warn_what_failed_in_danger_and_what_is_quiet_in_the_ink_it_is_given() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        for quiet in [theme.text_faint, theme.text, widgets::tip_hint(theme)] {
            assert_eq!(tone_ink(facts::Tone::Calm, quiet, &theme), quiet, "{name}: what is quiet is in the ink the place gives it");
        }
        assert_eq!(tone_ink(facts::Tone::Waiting, theme.text, &theme), theme.warn, "{name}: what waits for the person");
        assert_eq!(tone_ink(facts::Tone::Dirty, theme.text, &theme), theme.warn, "{name}: what changed");
        assert_eq!(tone_ink(facts::Tone::Failing, theme.text, &theme), theme.danger, "{name}: what failed");
        assert_ne!(tone_ink(facts::Tone::Waiting, theme.text, &theme), theme.waiting, "{name}: `waiting` is the colour of a dot and is not said in words");
    }
}

#[test]
fn every_tone_of_a_fact_is_read_on_the_sidebar_the_sheet_of_a_card_and_the_pane_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let pane = to_hsla(theme.term.bg);
        for (ground_name, ground) in [("the sidebar", theme.sidebar), ("the sheet of a card", theme.overlay), ("the pane", pane)] {
            for tone in [facts::Tone::Dirty, facts::Tone::Failing, facts::Tone::Waiting] {
                let seen = contrast(over(tone_ink(tone, theme.text, &theme), ground), ground);
                assert!(seen >= WORDS, "{}: the words of {tone:?} on {ground_name} read {seen:.2} to 1 and words need {WORDS}", scheme.name);
            }
        }
    }
}

#[test]
fn in_cursio_light_a_line_that_waits_is_the_deeper_amber_of_the_words_and_reads_on_the_sidebar_and_the_card() {
    let light = Theme::new(Appearance::Light);
    let ink = tone_ink(facts::Tone::Waiting, light.text_faint, &light);
    assert_eq!(ink, light.warn);
    assert!(ink.l < light.waiting.l, "deeper than the dot on a light ground: {} against {}", ink.l, light.waiting.l);
    for (ground_name, ground) in [("the sidebar", light.sidebar), ("the sheet of a card", light.overlay)] {
        assert!(contrast(ink, ground) >= WORDS, "on {ground_name}: {}", contrast(ink, ground));
    }
}
