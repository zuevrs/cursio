//! `nav_buttons` (b4145): the one switch that shows the capsule of Back and Forward, in the top bar of the tabs along the top and in the head of the list of the vertical tabs. Off unless the
//! file says `true`. A value that is not a yes or a no is a mistake of the file with its line and the rest of it is kept; Settings and the palette write one flat key at the top of the
//! file and change it in place; the template names it at its default among the keys of the top; the reference says what it does and what it does not do.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("nav_buttons")).count()
}

#[test]
fn it_is_off_unless_the_file_says_true_and_a_yes_reads_back() {
    assert!(!Config::default().nav_buttons, "off in a config that was never written: a window at rest shows none");
    assert!(!Config::parse("").unwrap().nav_buttons, "and in an empty file");
    assert!(Config::parse("nav_buttons = true\n").unwrap().nav_buttons);
    assert!(!Config::parse("nav_buttons = false\n").unwrap().nav_buttons);
    assert!(!Config::parse("tabs = \"vertical\"\ntabs_wheel = true\nwindow_follows_list = true\n").unwrap().nav_buttons, "no other key turns it on");
}

#[test]
fn a_value_that_is_not_a_yes_or_a_no_is_a_mistake_of_the_file_and_the_key_is_off() {
    for value in ["\"yes\"", "\"on\"", "\"true\"", "1", "2", "\"\"", "[true]"] {
        assert!(Config::parse(&format!("nav_buttons = {value}\n")).is_err(), "nav_buttons = {value}");
    }
    let (config, left_out) = Config::parse_keeping_the_good_keys("tabs = \"vertical\"\nnav_buttons = \"sometimes\"\ndensity = \"compact\"\n").unwrap();
    assert_eq!((config.tabs, config.density), (TabsLayout::Vertical, Density::Compact), "the rest of the file is kept");
    assert!(!config.nav_buttons, "a word that is not read is off");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("nav_buttons"), "{left_out:?}");
}

#[test]
fn settings_writes_one_flat_key_at_the_top_and_changes_it_in_place() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::NavButtons(true).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert!(config.nav_buttons, "written on");
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what it writes");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("nav_buttons = true"), "a plain yes in the file:\n{text}");
        let table = text.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = text.lines().position(|line| line.trim_start().starts_with("nav_buttons")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{text}");
        let back = apply(&text, &Pick::NavButtons(false).changes()).unwrap();
        assert!(!Config::parse(&back).unwrap().nav_buttons, "and off again");
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn writing_it_does_not_touch_the_switch_of_the_wheel_beside_it() {
    let start = "tabs_wheel = true\nwindow_follows_list = true\n";
    let config = Config::parse(&apply(start, &Pick::NavButtons(true).changes()).unwrap()).unwrap();
    assert!(config.nav_buttons && config.tabs_wheel && config.window_follows_list);
}

#[test]
fn the_template_names_it_at_its_default_among_the_keys_at_the_top() {
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line that begins {key}"));
    assert_eq!(TEMPLATE.lines().filter(|template| *template == "# nav_buttons = false").count(), 1);
    assert!(!Config::parse("nav_buttons = false\n").unwrap().nav_buttons, "the template's own line says what the default is");
    assert!(at("# nav_buttons") < at("# [terminal]"), "it is a key of the top, not of a table");
}

#[test]
fn the_reference_has_a_row_that_says_its_default_and_where_it_is_in_settings() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `nav_buttons` |")).expect("the table has a row for nav_buttons");
    for word in ["`false`", "`Back and forward`", "`Show back and forward buttons`", "held"] {
        assert!(row.contains(word), "the row of nav_buttons in REFERENCE.md does not say {word}");
    }
}
