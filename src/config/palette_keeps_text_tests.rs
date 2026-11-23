//! `palette_keeps_text` (b3632, Cursor's `preserveInput`): whether the palette opens with what was typed in it the last time. Off unless the file says `true`; a word that is not a yes or
//! a no is a mistake of the file that leaves the rest of it as it is (the key stays off); Settings writes one flat key at the top and changes it in place; the template and the reference
//! name it at its default.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_palette_opens_empty_unless_the_file_says_true() {
    assert!(!Config::default().palette_keeps_text, "off in a config that was never written");
    assert!(!Config::parse("").unwrap().palette_keeps_text, "and in an empty file");
    assert!(Config::parse("palette_keeps_text = true\n").unwrap().palette_keeps_text, "palette_keeps_text = true");
    assert!(!Config::parse("palette_keeps_text = false\n").unwrap().palette_keeps_text, "palette_keeps_text = false");
}

#[test]
fn a_value_that_is_not_a_yes_or_a_no_is_a_mistake_of_the_file_and_the_key_stays_off() {
    for value in ["\"yes\"", "\"on\"", "1", "\"true\"", "\"\"", "[true]"] {
        assert!(Config::parse(&format!("palette_keeps_text = {value}\n")).is_err(), "palette_keeps_text = {value}");
    }
    let text = "tabs = \"vertical\"\npalette_keeps_text = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density), (TabsLayout::Vertical, Density::Compact), "the rest of the file is kept");
    assert!(!config.palette_keeps_text, "a word that is not read leaves the key as it was: off");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("palette_keeps_text"), "{left_out:?}");
}

#[test]
fn settings_writes_one_flat_key_at_the_top_and_changes_it_in_place() {
    for start in [TEMPLATE, "theme = \"dark\"\nchain_hints = false\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let on = apply(start, &Pick::PaletteKeepsText(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(config.palette_keeps_text, "written on:\n{on}");
        assert_eq!(config.chain_hints, before.chain_hints, "the hints are not what it writes");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "nor is the rest of the file");
        assert_eq!(on.lines().filter(|line| line.trim_start().starts_with("palette_keeps_text")).count(), 1, "one key, never two:\n{on}");
        assert!(on.contains("palette_keeps_text = true"), "a plain yes in the file:\n{on}");
        let table = on.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = on.lines().position(|line| line.trim_start().starts_with("palette_keeps_text")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{on}");
        let off = apply(&on, &Pick::PaletteKeepsText(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().palette_keeps_text, "and off again");
        assert_eq!(off.lines().filter(|line| line.trim_start().starts_with("palette_keeps_text")).count(), 1, "the same key is changed in place:\n{off}");
    }
}

#[test]
fn the_template_and_the_reference_name_the_key_at_its_default() {
    let line = "# palette_keeps_text = false";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert!(!Config::parse(&line[2..]).unwrap().palette_keeps_text, "the template's own line says what the default is");
    let at = TEMPLATE.lines().position(|template| template == line).unwrap();
    assert!(at < TEMPLATE.lines().position(|template| template == "# [font]").unwrap(), "it is a key of the top, not of a table");
    let row = REFERENCE.lines().find(|row| row.starts_with("| `palette_keeps_text` |")).expect("the table has a row for palette_keeps_text");
    for word in ["`false`", "last typed", "selected", "Settings, Keyboard"] {
        assert!(row.contains(word), "the row of palette_keeps_text in REFERENCE.md does not say {word}");
    }
}
