//! `tab_status` (b3179; Rex Beta's `Show activity in tabs`, `Tab status` in Settings, which it shares with `tab_words`): whether a tab draws the mark of how its agent stands, the dot and the loader at the corner of its card. On unless the file says `false`
//! (a tab has always drawn it); a word or a number is a mistake of the file; one key at the top of the file when the setting writes it; the template and the reference say it with the same default.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_on_unless_the_file_says_false_and_each_value_reads_back() {
    assert!(Config::default().tab_status);
    assert!(Config::parse("").unwrap().tab_status);
    assert!(Config::parse("tabs = \"vertical\"\n").unwrap().tab_status, "the layout of the tabs does not take their marks away");
    assert!(Config::parse("tab_status = true\n").unwrap().tab_status);
    assert!(!Config::parse("tab_status = false\n").unwrap().tab_status);
    for text in ["tab_status = \"off\"", "tab_status = \"false\"", "tab_status = 0"] {
        assert!(Config::parse(text).is_err(), "{text}");
    }
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("tab_status")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let off = apply(start, &Pick::TabStatus(false).changes()).unwrap();
        let config = Config::parse(&off).unwrap();
        assert!(!config.tab_status);
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what this writes");
        assert_eq!(config.tab_icon_colour, before.tab_icon_colour, "nor the rule of the icon's colour: the mark of the state is not the icon's colour");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&off), 1, "one key is written, never two:\n{off}");
        assert!(off.contains("tab_status = false"), "{off}");
        let back = apply(&off, &Pick::TabStatus(true).changes()).unwrap();
        assert!(Config::parse(&back).unwrap().tab_status);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_template_and_the_reference_say_the_key_with_its_default() {
    assert!(TEMPLATE.contains("# tab_status = true"), "the template has the key, commented out, with what a tab has always done");
    assert_eq!(Config::parse("tab_status = true").unwrap().tab_status, Config::default().tab_status, "the template's line is the default");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `tab_status` |")).expect("docs/REFERENCE.md has a row for tab_status");
    assert!(row.starts_with("| `tab_status` | `true` |"), "the row has the default: {row}");
    for word in ["Show activity in tabs", "Hide activity in tabs", "dot"] {
        assert!(row.contains(word), "the row does not say {word:?}: {row}");
    }
}
