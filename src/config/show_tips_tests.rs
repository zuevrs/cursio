//! `show_tips` (b3395): the quiet line of tips under the field of the empty Thread. On unless the file says `false`; a word that is not a yes or a no is a mistake of the file that
//! leaves the rest of it as it is (the line stays); Settings writes one flat key at the top and changes it in place; the template and the reference name it at its default. What the
//! key does to a Thread is in `chat_ui/window_tests/tips_line.rs`, and what the switch of the settings does is in `settings_ui/window_tests/show_tips_switch.rs`.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_tips_are_on_unless_the_file_says_false() {
    assert!(Config::default().show_tips, "on in a config that was never written");
    assert!(Config::parse("").unwrap().show_tips, "and in an empty file");
    assert!(Config::parse("show_tips = true\n").unwrap().show_tips, "show_tips = true");
    assert!(!Config::parse("show_tips = false\n").unwrap().show_tips, "show_tips = false");
    assert!(Config::parse("draw_visuals = true\n").unwrap().show_tips, "another switch does not turn them off");
}

#[test]
fn a_value_that_is_not_a_yes_or_a_no_is_a_mistake_of_the_file_and_the_tips_stay_on() {
    for value in ["\"no\"", "\"off\"", "0", "\"false\"", "\"\"", "[false]"] {
        assert!(Config::parse(&format!("show_tips = {value}\n")).is_err(), "show_tips = {value}");
    }
    let text = "tabs = \"vertical\"\nshow_tips = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density), (TabsLayout::Vertical, Density::Compact), "the rest of the file is kept");
    assert!(config.show_tips, "a word that is not read leaves the tips as they were: on");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("show_tips"), "{left_out:?}");
}

#[test]
fn settings_writes_one_flat_key_at_the_top_and_changes_it_in_place() {
    for start in [TEMPLATE, "theme = \"dark\"\ndraw_visuals = true\n\n[terminal]\nscrollback = 5000\n", ""] {
        let before = Config::parse(start).unwrap();
        let off = apply(start, &Pick::ShowTips(false).changes()).unwrap();
        let config = Config::parse(&off).unwrap();
        assert!(!config.show_tips, "written off:\n{off}");
        assert_eq!(config.draw_visuals, before.draw_visuals, "the other switch is not what it writes");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "nor is the rest of the file");
        assert_eq!(off.lines().filter(|line| line.trim_start().starts_with("show_tips")).count(), 1, "one key, never two:\n{off}");
        assert!(off.contains("show_tips = false"), "a plain no in the file:\n{off}");
        let table = off.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = off.lines().position(|line| line.trim_start().starts_with("show_tips")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{off}");
        let on = apply(&off, &Pick::ShowTips(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().show_tips, "and on again");
        assert_eq!(on.lines().filter(|line| line.trim_start().starts_with("show_tips")).count(), 1, "the same key is changed in place:\n{on}");
    }
}

#[test]
fn the_template_and_the_reference_name_the_key_at_its_default() {
    let line = "# show_tips = true";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert!(Config::parse(&line[2..]).unwrap().show_tips, "the template's own line says what the default is");
    let row = REFERENCE.lines().find(|row| row.starts_with("| `show_tips` |")).expect("the table has a row for show_tips");
    for word in ["`true`", "`false` leaves the field alone", "cross", "less motion", "`Show tips in a new Thread`"] {
        assert!(row.contains(word), "the row of show_tips in REFERENCE.md does not say {word}");
    }
}
