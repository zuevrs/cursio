//! `diff_colours`: standard unless the file says colour_blind or high_contrast, a word that is not one of the three is a mistake of the file (as `text_contrast` is), one key at the top of the
//! file when the setting writes it, and documented in the reference and in the template with the same default.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_standard_unless_the_file_says_another_word() {
    assert_eq!(Config::default().diff_colours, DiffColours::Standard);
    assert_eq!(Config::parse("").unwrap().diff_colours, DiffColours::Standard);
    assert_eq!(Config::parse("diff_colours = \"colour_blind\"\n").unwrap().diff_colours, DiffColours::ColourBlind);
    assert_eq!(Config::parse("diff_colours = \"high_contrast\"\n").unwrap().diff_colours, DiffColours::HighContrast);
    for word in ["standard", "colour_blind", "high_contrast"] {
        let read = Config::parse(&format!("diff_colours = \"{word}\"")).unwrap().diff_colours;
        assert_eq!(read.word(), word);
    }
    // The look's own marks of a state are not this key's: the other keys of the look are as they were.
    let blind = Config::parse("diff_colours = \"colour_blind\"\n").unwrap();
    assert_eq!(blind.text_contrast, Config::default().text_contrast);
    assert_eq!(blind.terminal, Config::default().terminal);
}

#[test]
fn a_word_that_is_not_one_of_the_three_is_a_mistake_of_the_file() {
    for word in ["colourblind", "Standard", "HIGH_CONTRAST", "", "high-contrast", "deuteranopia", "1"] {
        assert!(Config::parse(&format!("diff_colours = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("diff_colours = true").is_err());
    assert!(Config::parse("diff_colours = 2").is_err());
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("diff_colours")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ndensity = \"compact\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        for choice in [DiffColours::ColourBlind, DiffColours::HighContrast] {
            let text = apply(start, &Pick::DiffColours(choice).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.diff_colours, choice);
            assert_eq!(config.density, before.density, "the rows are as they were");
            assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
            assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
            let back = apply(&text, &Pick::DiffColours(DiffColours::Standard).changes()).unwrap();
            assert_eq!(Config::parse(&back).unwrap().diff_colours, DiffColours::Standard);
            assert_eq!(keys(&back), 1, "the same key is changed in place");
        }
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(REFERENCE.contains("| `diff_colours` | `\"standard\"` |"), "docs/REFERENCE.md has a row for diff_colours with its default");
    assert!(TEMPLATE.contains("# diff_colours = \"standard\""), "the template has the key, commented out, with today's word");
}
