//! `tabs_wheel` (b1850, B3): the switch that makes a scroll over the list of the vertical tabs walk the tabs. Off unless the file says `true`. A value that is not a yes or a no is a mistake of the
//! file with its line and the rest of it is kept; Settings writes one flat key at the top of the file and changes it in place; the template names it at its default among the keys of the top; the
//! reference says what it does and what it does not do.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn lines_of(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("tabs_wheel")).count()
}

#[test]
fn it_is_off_unless_the_file_says_true_and_a_yes_reads_back() {
    assert!(!Config::default().tabs_wheel, "off in a config that was never written");
    assert!(!Config::parse("").unwrap().tabs_wheel, "and in an empty file");
    assert!(Config::parse("tabs_wheel = true\n").unwrap().tabs_wheel);
    assert!(!Config::parse("tabs_wheel = false\n").unwrap().tabs_wheel);
    assert!(!Config::parse("tabs = \"vertical\"\ntabs_hide = \"auto\"\nwindow_follows_list = true\n").unwrap().tabs_wheel, "no other key turns it on");
}

#[test]
fn a_value_that_is_not_a_yes_or_a_no_is_a_mistake_of_the_file_and_the_key_is_off() {
    for value in ["\"yes\"", "\"on\"", "\"true\"", "1", "2", "\"\"", "[true]"] {
        assert!(Config::parse(&format!("tabs_wheel = {value}\n")).is_err(), "tabs_wheel = {value}");
    }
    let (config, left_out) = Config::parse_keeping_the_good_keys("tabs = \"vertical\"\ntabs_wheel = \"sometimes\"\ndensity = \"compact\"\n").unwrap();
    assert_eq!((config.tabs, config.density), (TabsLayout::Vertical, Density::Compact), "the rest of the file is kept");
    assert!(!config.tabs_wheel, "a word that is not read is off");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("tabs_wheel"), "{left_out:?}");
}

#[test]
fn settings_writes_one_flat_key_at_the_top_and_changes_it_in_place() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::TabsWheel(true).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert!(config.tabs_wheel, "written on");
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what it writes");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(lines_of(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("tabs_wheel = true"), "a plain yes in the file:\n{text}");
        let table = text.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = text.lines().position(|line| line.trim_start().starts_with("tabs_wheel")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{text}");
        let back = apply(&text, &Pick::TabsWheel(false).changes()).unwrap();
        assert!(!Config::parse(&back).unwrap().tabs_wheel, "and off again");
        assert_eq!(lines_of(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn writing_it_does_not_touch_the_switch_of_the_window_beside_it() {
    let start = "window_follows_list = true\ncomputers_only_online = true\n";
    let config = Config::parse(&apply(start, &Pick::TabsWheel(true).changes()).unwrap()).unwrap();
    assert!(config.tabs_wheel && config.window_follows_list && config.computers_only_online);
}

#[test]
fn the_template_names_it_at_its_default_among_the_keys_at_the_top() {
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line that begins {key}"));
    assert_eq!(TEMPLATE.lines().filter(|template| *template == "# tabs_wheel = false").count(), 1);
    assert!(!Config::parse("tabs_wheel = false\n").unwrap().tabs_wheel, "the template's own line says what the default is");
    assert!(at("# tabs_wheel") < at("# [font]"), "it is a key of the top, not of a table");
}

#[test]
fn the_reference_has_a_row_that_says_its_default_and_where_it_is_in_settings() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `tabs_wheel` |")).expect("the table has a row for tabs_wheel");
    for word in ["`false`", "`Switch tabs with the wheel`"] {
        assert!(row.contains(word), "the row of tabs_wheel in REFERENCE.md does not say {word}");
    }
}
