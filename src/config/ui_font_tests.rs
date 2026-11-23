//! `ui_font`, the family of the words of the window: the system's own for a file that says nothing, a family that is named kept as it is written, a number or a list a mistake of the file, one key at the
//! top of the file when the setting writes it, and the template and the reference that carry the key.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_draws_the_window_in_the_family_of_the_system() {
    for text in ["", "theme = \"dark\"\n", "[font]\nfamily = \"Fira Code\"\n", TEMPLATE] {
        assert_eq!(Config::parse(text).unwrap().ui_font.trim(), "", "{text:?}");
    }
    assert_eq!(Config::default().ui_font, "");
}

#[test]
fn a_family_that_is_named_is_read_as_it_is_written_and_the_panes_are_not_moved_by_it() {
    let config = Config::parse("ui_font = \"Inter\"\n\n[font]\nfamily = \"Fira Code\"\n").unwrap();
    assert_eq!(config.ui_font, "Inter");
    assert_eq!(config.font.family, "Fira Code", "the family of the panes is its own key's");
    assert_eq!(config.font.code_mono(), "Fira Code", "and so is the family of code");
}

#[test]
fn a_number_or_a_list_is_a_mistake_of_the_file() {
    for text in ["ui_font = 5", "ui_font = true", "ui_font = [\"Inter\"]"] {
        assert!(Config::parse(text).is_err(), "{text}");
    }
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("ui_font ")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ndensity = \"compact\"\n\n[font]\nsize = 15\n"] {
        let before = Config::parse(start).unwrap();
        let named = apply(start, &Pick::UiFont("Inter".into()).changes()).unwrap();
        let config = Config::parse(&named).unwrap();
        assert_eq!(config.ui_font, "Inter", "{named}");
        assert_eq!((config.density, config.font.size, config.font.family.clone()), (before.density, before.font.size, before.font.family.clone()), "the rest of the file is as it was");
        assert_eq!(keys(&named), 1, "one key is written, never two:\n{named}");
        let again = apply(&named, &Pick::UiFont("Roboto".into()).changes()).unwrap();
        assert_eq!(Config::parse(&again).unwrap().ui_font, "Roboto");
        assert_eq!(keys(&again), 1, "the same key is changed in place");
        // The system's own again: the key is empty, which is what a file that says nothing has.
        let back = apply(&again, &Pick::UiFont(String::new()).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().ui_font, "", "{back}");
        assert!(keys(&back) <= 1, "never two keys:\n{back}");
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(REFERENCE.contains("| `ui_font` | `\"\"` |"), "docs/REFERENCE.md has a row for ui_font with its default");
    let line = TEMPLATE.lines().find(|line| line.starts_with("# ui_font = ")).expect("the template has the key, commented out");
    assert_eq!(Config::parse(&line[2..]).unwrap().ui_font, "", "the line as a person turns it on is today's value");
}
