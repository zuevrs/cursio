//! `pane_style` (`build104` t7): comfortable unless the file says compact, a word that is not one of the two is a mistake of the file (as `density`
//! is), one key at the top of the file when the setting writes it, not the key of the rows (`density`), and documented in the reference.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_comfortable_unless_the_file_says_compact_and_the_rows_are_the_other_keys() {
    assert_eq!(Config::default().pane_style, PaneStyle::Comfortable);
    assert_eq!(Config::parse("").unwrap().pane_style, PaneStyle::Comfortable);
    let compact = Config::parse("pane_style = \"compact\"\n").unwrap();
    assert_eq!(compact.pane_style, PaneStyle::Compact);
    assert_eq!(compact.density, Density::Comfortable, "the rows of the lists are the other key's");
    let rows = Config::parse("density = \"compact\"\n").unwrap();
    assert_eq!(rows.pane_style, PaneStyle::Comfortable, "and the head of a pane is not the rows'");
    for word in ["comfortable", "compact"] {
        let read = Config::parse(&format!("pane_style = \"{word}\"")).unwrap().pane_style;
        assert_eq!(read.word(), word);
    }
}

#[test]
fn a_word_that_is_not_one_of_the_two_is_a_mistake_of_the_file() {
    for word in ["tight", "Compact", "COMFORTABLE", "", "wide", "1"] {
        assert!(Config::parse(&format!("pane_style = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("pane_style = true").is_err());
    assert!(Config::parse("pane_style = 2").is_err());
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("pane_style")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ndensity = \"compact\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::PaneStyle(PaneStyle::Compact).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.pane_style, PaneStyle::Compact);
        assert_eq!(config.density, before.density, "the rows are as they were");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        let back = apply(&text, &Pick::PaneStyle(PaneStyle::Comfortable).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().pane_style, PaneStyle::Comfortable);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(REFERENCE.contains("| `pane_style` |"), "docs/REFERENCE.md has a row for pane_style");
    assert!(TEMPLATE.contains("# pane_style = \"comfortable\""), "the template has the key, commented out, with today's word");
}
