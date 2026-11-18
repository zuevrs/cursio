//! `text_contrast` (b2025): normal unless the file says higher, a word that is not one of the two is a mistake of the file (as `pane_style` is), one key at the top of the
//! file when the setting writes it, and documented in the reference and in the template with the same default.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_normal_unless_the_file_says_higher() {
    assert_eq!(Config::default().text_contrast, TextContrast::Normal);
    assert_eq!(Config::parse("").unwrap().text_contrast, TextContrast::Normal);
    assert_eq!(Config::parse("text_contrast = \"higher\"\n").unwrap().text_contrast, TextContrast::Higher);
    for word in ["normal", "higher"] {
        let read = Config::parse(&format!("text_contrast = \"{word}\"")).unwrap().text_contrast;
        assert_eq!(read.word(), word);
    }
    // The text of a pane is not this key's, and neither is the look's own colours: the other keys of the look are as they were.
    let higher = Config::parse("text_contrast = \"higher\"\n").unwrap();
    assert_eq!(higher.terminal, Config::default().terminal);
    assert_eq!(higher.pane_style, PaneStyle::Comfortable);
}

#[test]
fn a_word_that_is_not_one_of_the_two_is_a_mistake_of_the_file() {
    for word in ["high", "Higher", "HIGHER", "", "lower", "1", "max"] {
        assert!(Config::parse(&format!("text_contrast = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("text_contrast = true").is_err());
    assert!(Config::parse("text_contrast = 2").is_err());
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("text_contrast")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ndensity = \"compact\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::TextContrast(TextContrast::Higher).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.text_contrast, TextContrast::Higher);
        assert_eq!(config.density, before.density, "the rows are as they were");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        let back = apply(&text, &Pick::TextContrast(TextContrast::Normal).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().text_contrast, TextContrast::Normal);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(REFERENCE.contains("| `text_contrast` | `\"normal\"` |"), "docs/REFERENCE.md has a row for text_contrast with its default");
    assert!(TEMPLATE.contains("# text_contrast = \"normal\""), "the template has the key, commented out, with today's word");
}
