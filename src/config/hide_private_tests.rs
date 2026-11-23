//! `hide_private`: off unless the file says true, a word or a number is a mistake of the file, one key at the top of the file when the setting writes it, and documented in the reference and in
//! the template with the same default.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_off_unless_the_file_says_true() {
    assert!(!Config::default().hide_private);
    assert!(!Config::parse("").unwrap().hide_private);
    assert!(Config::parse("hide_private = true\n").unwrap().hide_private);
    assert!(!Config::parse("hide_private = false\n").unwrap().hide_private);
}

#[test]
fn a_word_or_a_number_is_a_mistake_of_the_file() {
    for text in ["hide_private = \"yes\"", "hide_private = 1", "hide_private = [true]"] {
        assert!(Config::parse(text).is_err(), "{text}");
    }
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("hide_private")).count()
}

#[test]
fn the_setting_writes_one_key_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ndensity = \"compact\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        for on in [true, false] {
            let text = apply(start, &Pick::HidePrivate(on).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.hide_private, on);
            assert_eq!(config.density, before.density, "the rows are as they were");
            assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
            assert_eq!(config.secure_keyboard_entry, before.secure_keyboard_entry, "the other key of privacy is not touched");
            assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        }
        let on = apply(start, &Pick::HidePrivate(true).changes()).unwrap();
        let back = apply(&on, &Pick::HidePrivate(false).changes()).unwrap();
        assert!(!Config::parse(&back).unwrap().hide_private);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(REFERENCE.contains("| `hide_private` | `false` |"), "docs/REFERENCE.md has a row for hide_private with its default");
    assert!(TEMPLATE.contains("# hide_private = false"), "the template has the key, commented out, with today's value");
}
