//! `pane_glass`: one switch of the file, off unless it says `true`. A value that is not a yes or a no is a mistake of the file with its line, and the rest of it is kept (the key is then off,
//! as it was); one flat key at the top of the file when Settings writes it, and the same key changed in place; the template names it at its default among the keys of the top; the reference has a
//! row for it.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn lines_of(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("pane_glass")).count()
}

#[test]
fn it_is_off_unless_the_file_says_true_and_a_yes_reads_back() {
    assert!(!Config::default().pane_glass, "off in a config that was never written");
    assert!(!Config::parse("").unwrap().pane_glass, "and in an empty file");
    assert!(Config::parse("pane_glass = true\n").unwrap().pane_glass);
    assert!(!Config::parse("pane_glass = false\n").unwrap().pane_glass);
    assert!(!Config::parse("tabs = \"vertical\"\nwindow_follows_list = true\n").unwrap().pane_glass, "no other key turns it on");
}

#[test]
fn a_value_that_is_not_a_yes_or_a_no_is_a_mistake_of_the_file_and_the_key_is_off() {
    for value in ["\"yes\"", "\"on\"", "\"true\"", "1", "2", "\"\"", "[true]"] {
        assert!(Config::parse(&format!("pane_glass = {value}\n")).is_err(), "pane_glass = {value}");
    }
    let text = "tabs = \"vertical\"\npane_glass = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density), (TabsLayout::Vertical, Density::Compact), "the rest of the file is kept");
    assert!(!config.pane_glass, "a word that is not read is off");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("pane_glass"), "{left_out:?}");
}

#[test]
fn settings_writes_one_flat_key_at_the_top_and_changes_it_in_place() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::PaneGlass(true).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert!(config.pane_glass, "written on");
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what it writes");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(lines_of(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("pane_glass = true"), "a plain yes in the file:\n{text}");
        let table = text.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = text.lines().position(|line| line.trim_start().starts_with("pane_glass")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{text}");
        let back = apply(&text, &Pick::PaneGlass(false).changes()).unwrap();
        assert!(!Config::parse(&back).unwrap().pane_glass, "and off again");
        assert_eq!(lines_of(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line that begins {key}"));
    assert_eq!(TEMPLATE.lines().filter(|line| *line == "# pane_glass = false").count(), 1);
    assert!(!Config::parse("pane_glass = false").unwrap().pane_glass, "the template's own line says what the default is");
    assert!(at("# pane_glass") < at("# [font]"), "it is a key of the top, not of a table");
}

#[test]
fn the_reference_has_a_row_for_the_key_with_its_default() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `pane_glass` |")).expect("the table has a row for pane_glass");
    assert!(row.contains("`false`"), "{row}");
}
