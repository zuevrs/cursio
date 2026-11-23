//! `font_smoothing` (b2899): system unless the file says antialiased, a word that is not one of the two is a mistake of the file (as `text_contrast` is), one key at the top of the file when the
//! setting writes it, and documented in the reference and in the template with the same default.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_the_systems_own_unless_the_file_says_antialiased() {
    assert_eq!(Config::default().font_smoothing, FontSmoothing::System);
    assert_eq!(Config::parse("").unwrap().font_smoothing, FontSmoothing::System);
    assert_eq!(Config::parse("font_smoothing = \"antialiased\"\n").unwrap().font_smoothing, FontSmoothing::Antialiased);
    for word in ["system", "antialiased"] {
        let read = Config::parse(&format!("font_smoothing = \"{word}\"")).unwrap().font_smoothing;
        assert_eq!(read.word(), word);
    }
    // It is how pale text is drawn and nothing of the look: the other keys are as they were.
    let thin = Config::parse("font_smoothing = \"antialiased\"\n").unwrap();
    assert_eq!(thin.font, Config::default().font);
    assert_eq!(thin.text_contrast, TextContrast::Normal);
    assert!(thin.tint_with_theme);
}

#[test]
fn a_word_that_is_not_one_of_the_two_is_a_mistake_of_the_file() {
    for word in ["none", "Antialiased", "ANTIALIASED", "", "off", "on", "light"] {
        assert!(Config::parse(&format!("font_smoothing = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("font_smoothing = true").is_err());
    assert!(Config::parse("font_smoothing = 0").is_err());
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("font_smoothing")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ndensity = \"compact\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::FontSmoothing(FontSmoothing::Antialiased).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.font_smoothing, FontSmoothing::Antialiased);
        assert_eq!(config.density, before.density, "the rows are as they were");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        let back = apply(&text, &Pick::FontSmoothing(FontSmoothing::System).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().font_smoothing, FontSmoothing::System);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(REFERENCE.contains("| `font_smoothing` | `\"system\"` |"), "docs/REFERENCE.md has a row for font_smoothing with its default");
    assert!(TEMPLATE.contains("# font_smoothing = \"system\""), "the template has the key, commented out, with today's word");
}
