//! `chain_hints` (b3178): the switch of the card that lists what the next key does while a prefix or the first key of a sequence is waited for. On
//! unless the file says `false`; a word that is not a yes or a no is a mistake of the file that leaves the rest of it as it is (the key stays on);
//! Settings writes one flat key at the top and changes it in place; the template and the reference name it at its default.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_hints_are_on_unless_the_file_says_false() {
    assert!(Config::default().chain_hints, "on in a config that was never written");
    assert!(Config::parse("").unwrap().chain_hints, "and in an empty file");
    assert!(Config::parse("chain_hints = true\n").unwrap().chain_hints, "chain_hints = true");
    assert!(!Config::parse("chain_hints = false\n").unwrap().chain_hints, "chain_hints = false");
    assert!(Config::parse("keymap_prefix = \"ctrl-b\"\n").unwrap().chain_hints, "a prefix does not turn them off");
}

#[test]
fn a_value_that_is_not_a_yes_or_a_no_is_a_mistake_of_the_file_and_the_hints_stay_on() {
    for value in ["\"no\"", "\"off\"", "0", "\"false\"", "\"\"", "[false]"] {
        assert!(Config::parse(&format!("chain_hints = {value}\n")).is_err(), "chain_hints = {value}");
    }
    let text = "tabs = \"vertical\"\nchain_hints = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density), (TabsLayout::Vertical, Density::Compact), "the rest of the file is kept");
    assert!(config.chain_hints, "a word that is not read leaves the hints as they were: on");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("chain_hints"), "{left_out:?}");
}

#[test]
fn settings_writes_one_flat_key_at_the_top_and_changes_it_in_place() {
    for start in [TEMPLATE, "theme = \"dark\"\nkeymap_prefix = \"ctrl-b\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let off = apply(start, &Pick::ChainHints(false).changes()).unwrap();
        let config = Config::parse(&off).unwrap();
        assert!(!config.chain_hints, "written off:\n{off}");
        assert_eq!(config.keymap_prefix, before.keymap_prefix, "the prefix is not what it writes");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "nor is the rest of the file");
        assert_eq!(off.lines().filter(|line| line.trim_start().starts_with("chain_hints")).count(), 1, "one key, never two:\n{off}");
        assert!(off.contains("chain_hints = false"), "a plain no in the file:\n{off}");
        let table = off.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = off.lines().position(|line| line.trim_start().starts_with("chain_hints")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{off}");
        let on = apply(&off, &Pick::ChainHints(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().chain_hints, "and on again");
        assert_eq!(on.lines().filter(|line| line.trim_start().starts_with("chain_hints")).count(), 1, "the same key is changed in place:\n{on}");
    }
}

#[test]
fn the_template_and_the_reference_name_the_key_at_its_default() {
    let line = "# chain_hints = true";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert!(Config::parse(&line[2..]).unwrap().chain_hints, "the template's own line says what the default is");
    let at = TEMPLATE.lines().position(|template| template == line).unwrap();
    assert!(at < TEMPLATE.lines().position(|template| template == "# [font]").unwrap(), "it is a key of the top, not of a table");
    let row = REFERENCE.lines().find(|row| row.starts_with("| `chain_hints` |")).expect("the table has a row for chain_hints");
    for word in ["`true`", "`keymap_prefix`", "`false` draws no card", "next key still runs its command", "`Key sequence hints`"] {
        assert!(row.contains(word), "the row of chain_hints in REFERENCE.md does not say {word}");
    }
}
