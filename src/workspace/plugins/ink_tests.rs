//! What a plugin says in colour is of two kinds. A chip on the strip, the letter and the pill on a plugin's card are WORDS (read at 4.5 to 1) and take
//! the words' own colours, `warn` and `ok`; the dot and the line round the pill of a toast, and the wash under the letter and the pill, are MARKS
//! (seen at 3 to 1) and keep `waiting` and `done`. In Cursio Light the dots read 3.4 to 3.8 on the pane, so a word in one of them was hard to read.

use super::*;
use crate::design;
use crate::theme::{Appearance, contrast, over, schemes, to_hsla};

/// What a word is read at (WCAG 1.4.3).
const WORDS: f32 = 4.5;

#[test]
fn a_chip_says_how_it_stands_in_the_colours_of_words_and_one_with_no_tone_is_read_and_not_faint() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        assert_eq!(chip_ink(look_of(Some(PluginTone::Warn)), &theme), theme.warn, "{name}: a chip that warns is in `warn`");
        assert_eq!(chip_ink(look_of(Some(PluginTone::Good)), &theme), theme.ok, "{name}: a chip that is good is in `ok`");
        assert_eq!(chip_ink(look_of(Some(PluginTone::Bad)), &theme), theme.danger, "{name}: a chip that is bad");
        assert_eq!(chip_ink(look_of(Some(PluginTone::Accent)), &theme), theme.working(), "{name}: a chip that works");
        assert_eq!(chip_ink(look_of(None), &theme), theme.text_dim, "{name}: a chip with no tone is read");
    }
}

#[test]
fn the_pill_of_a_toast_is_a_mark_and_keeps_the_colours_of_a_dot() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        assert_eq!(toast_ink(Level::Ok, &theme), theme.done, "{name}: its dot and its ring are `done`");
        assert_eq!(toast_ink(Level::Warn, &theme), theme.waiting, "{name}: and `waiting`");
        assert_eq!(toast_ink(Level::Error, &theme), theme.danger, "{name}: a failure is `danger` in both");
        assert_eq!(toast_ink(Level::Info, &theme), theme.text, "{name}: and plain news is the text's");
    }
}

#[test]
fn the_mood_of_a_plugin_has_a_dots_colour_for_the_wash_and_the_words_colour_for_the_letter_and_the_pill() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        assert_eq!(mood_colours(Mood::Good, &theme), (theme.done, theme.ok), "{name}: a plugin that runs");
        assert_eq!(mood_colours(Mood::Warn, &theme), (theme.waiting, theme.warn), "{name}: a plugin that waits for the person");
        for mood in [Mood::Calm, Mood::Busy, Mood::Bad] {
            let (tint, ink) = mood_colours(mood, &theme);
            assert_eq!(tint, ink, "{name}: {mood:?} is one colour for the wash and for the words");
        }
    }
}

#[test]
fn the_letter_and_the_pill_of_a_card_are_read_on_the_wash_that_they_lie_on_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        // The card is the raised tone; the tile's wash is 16 per cent of the tint and the pill's 14 (`settings_ui::plugins_page`).
        let card = Hsla { a: 1.0, ..design::fill(&theme, design::Tone::Raised) };
        for mood in [Mood::Calm, Mood::Good, Mood::Warn, Mood::Bad] {
            let (tint, ink) = mood_colours(mood, &theme);
            for (what, amount) in [("the tile", 0.16), ("the pill", 0.14)] {
                let wash = over(tint.opacity(amount), card);
                let seen = contrast(ink, wash);
                assert!(seen >= WORDS, "{}: the words of {mood:?} on {what} read {seen:.2} to 1 and words need {WORDS}", scheme.name);
            }
        }
    }
}

#[test]
fn in_cursio_light_a_chip_that_warns_reads_on_the_pane_and_was_not_in_the_dots_colour_before() {
    let light = Theme::new(Appearance::Light);
    let pane = to_hsla(light.term.bg);
    let ink = chip_ink(look_of(Some(PluginTone::Warn)), &light);
    assert!(contrast(ink, pane) >= WORDS, "the words of a chip on the pane: {}", contrast(ink, pane));
    assert!(ink.l < toast_ink(Level::Warn, &light).l, "deeper than the dot of the toast that says the same");
}
