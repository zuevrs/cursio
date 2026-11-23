//! `tint_with_theme` (b3480): on unless the file says off, a word that is not a boolean is a mistake of the file, one key at the top of the file when the setting writes it, and
//! documented in the reference and in the template with the same default.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_on_unless_the_file_says_off() {
    assert!(Config::default().tint_with_theme);
    assert!(Config::parse("").unwrap().tint_with_theme);
    assert!(Config::parse("tint_with_theme = true\n").unwrap().tint_with_theme);
    assert!(!Config::parse("tint_with_theme = false\n").unwrap().tint_with_theme);
    // It is the surfaces of the window and nothing else of the look: the other keys are as they were.
    let off = Config::parse("tint_with_theme = false\n").unwrap();
    assert_eq!(off.terminal, Config::default().terminal);
    assert_eq!(off.text_contrast, TextContrast::Normal);
    assert_eq!(off.interface_style, Config::default().interface_style);
}

#[test]
fn a_word_that_is_not_a_boolean_is_a_mistake_of_the_file() {
    for value in ["\"off\"", "\"false\"", "0", "\"\"", "2"] {
        assert!(Config::parse(&format!("tint_with_theme = {value}")).is_err(), "{value}");
    }
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("tint_with_theme")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ndensity = \"compact\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::TintWithTheme(false).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert!(!config.tint_with_theme);
        assert_eq!(config.density, before.density, "the rows are as they were");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        let back = apply(&text, &Pick::TintWithTheme(true).changes()).unwrap();
        assert!(Config::parse(&back).unwrap().tint_with_theme);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(REFERENCE.contains("| `tint_with_theme` | `true` |"), "docs/REFERENCE.md has a row for tint_with_theme with its default");
    assert!(TEMPLATE.contains("# tint_with_theme = true"), "the template has the key, commented out, with today's word");
}
