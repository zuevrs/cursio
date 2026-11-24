//! `show_status_bar` (b3559): the status bar of the Thread, the chain that says where it works and the chips of where it runs. On unless the file says `false`; a word that is not a yes or a no is
//! a mistake of the file that leaves the rest of it as it is (the bar stays); Settings writes one flat key at the top and changes it in place; the template and the reference name it at its
//! default. What the key does to a Thread is in `chat_ui/window_tests/status_bar_off.rs`, and what the switch of the settings does is in `settings_ui/window_tests/show_status_bar_switch.rs`.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_status_bar_is_on_unless_the_file_says_false() {
    assert!(Config::default().show_status_bar, "on in a config that was never written");
    assert!(Config::parse("").unwrap().show_status_bar, "and in an empty file");
    assert!(Config::parse("show_status_bar = true\n").unwrap().show_status_bar, "show_status_bar = true");
    assert!(!Config::parse("show_status_bar = false\n").unwrap().show_status_bar, "show_status_bar = false");
    assert!(Config::parse("show_tips = false\n").unwrap().show_status_bar, "another switch does not turn it off");
}

#[test]
fn a_value_that_is_not_a_yes_or_a_no_is_a_mistake_of_the_file_and_the_status_bar_stays_on() {
    for value in ["\"no\"", "\"off\"", "0", "\"false\"", "\"\"", "[false]"] {
        assert!(Config::parse(&format!("show_status_bar = {value}\n")).is_err(), "show_status_bar = {value}");
    }
    let text = "tabs = \"vertical\"\nshow_status_bar = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density), (TabsLayout::Vertical, Density::Compact), "the rest of the file is kept");
    assert!(config.show_status_bar, "a word that is not read leaves the bar as it was: on");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("show_status_bar"), "{left_out:?}");
}

#[test]
fn settings_writes_one_flat_key_at_the_top_and_changes_it_in_place() {
    for start in [TEMPLATE, "theme = \"dark\"\nshow_tips = false\n\n[terminal]\nscrollback = 5000\n", ""] {
        let before = Config::parse(start).unwrap();
        let off = apply(start, &Pick::ShowStatusBar(false).changes()).unwrap();
        let config = Config::parse(&off).unwrap();
        assert!(!config.show_status_bar, "written off:\n{off}");
        assert_eq!(config.show_tips, before.show_tips, "the other switch is not what it writes");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "nor is the rest of the file");
        assert_eq!(off.lines().filter(|line| line.trim_start().starts_with("show_status_bar")).count(), 1, "one key, never two:\n{off}");
        assert!(off.contains("show_status_bar = false"), "a plain no in the file:\n{off}");
        let table = off.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = off.lines().position(|line| line.trim_start().starts_with("show_status_bar")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{off}");
        let on = apply(&off, &Pick::ShowStatusBar(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().show_status_bar, "and on again");
        assert_eq!(on.lines().filter(|line| line.trim_start().starts_with("show_status_bar")).count(), 1, "the same key is changed in place:\n{on}");
    }
}

#[test]
fn the_template_and_the_reference_name_the_key_at_its_default() {
    let line = "# show_status_bar = true";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert!(Config::parse(&line[2..]).unwrap().show_status_bar, "the template's own line says what the default is");
    let row = REFERENCE.lines().find(|row| row.starts_with("| `show_status_bar` |")).expect("the table has a row for show_status_bar");
    for word in ["`true`", "`false`", "where it works", "`Show the status bar in a Thread`"] {
        assert!(row.contains(word), "the row of show_status_bar in REFERENCE.md does not say {word}");
    }
}
