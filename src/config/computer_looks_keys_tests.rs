//! `computer_icons` and `computers_hidden` (his A1065, b3510, b3512): the picture that each computer has in the lists (entries `NAME=picture`) and the computers that the list of the tabs leaves out (their names), kept as two lists of
//! text at the top of the file. Each is empty unless the file names entries, a value that is not a list of text is a mistake of the file with its line and the rest of the file is kept, Settings writes the whole list under one flat key and
//! changes the same key in place, the template names both keys and the reference says what each does.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn lines_of(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(key)).count()
}

#[test]
fn the_lists_are_empty_unless_the_file_names_entries() {
    let none = Config::default();
    assert!(none.computer_icons.is_empty(), "a config that was never written");
    assert!(Config::parse("").unwrap().computer_icons.is_empty(), "and an empty file");
    let config = Config::parse("computer_icons = [\"devbox=bot\", \"lab=globe\"]\n").unwrap();
    assert_eq!(config.computer_icons, ["devbox=bot", "lab=globe"]);
    assert!(none.computers_hidden.is_empty() && Config::parse("").unwrap().computers_hidden.is_empty());
    let config = Config::parse("computers_hidden = [\"old-mac\"]\n").unwrap();
    assert_eq!(config.computers_hidden, ["old-mac"]);
}

#[test]
fn a_value_that_is_not_a_list_of_text_is_a_mistake_of_the_file_and_the_rest_of_it_is_kept() {
    for value in ["\"devbox=bot\"", "true", "1", "[1, 2]"] {
        assert!(Config::parse(&format!("computer_icons = {value}\n")).is_err(), "computer_icons = {value}");
        assert!(Config::parse(&format!("computers_hidden = {value}\n")).is_err(), "computers_hidden = {value}");
    }
    let (config, left_out) = Config::parse_keeping_the_good_keys("tabs = \"vertical\"\ncomputer_icons = \"bot\"\ndensity = \"compact\"\n").unwrap();
    assert_eq!((config.tabs, config.density), (TabsLayout::Vertical, Density::Compact), "the rest of the file is kept");
    assert!(config.computer_icons.is_empty());
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("computer_icons"), "{left_out:?}");
}

#[test]
fn settings_writes_each_list_as_one_flat_key_at_the_top_and_changes_it_in_place() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::ComputerIcons(vec!["devbox=bot".to_string()]).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.computer_icons, ["devbox=bot"], "written");
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what it writes");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(lines_of(&text, "computer_icons"), 1, "one key is written, never two:\n{text}");
        let table = text.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = text.lines().position(|line| line.trim_start().starts_with("computer_icons")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{text}");
        let back = apply(&text, &Pick::ComputerIcons(Vec::new()).changes()).unwrap();
        assert!(Config::parse(&back).unwrap().computer_icons.is_empty(), "and the first picture again for each");
        assert_eq!(lines_of(&back, "computer_icons"), 1, "the same key is changed in place:\n{back}");
        let text = apply(start, &Pick::ComputersHidden(vec!["old-mac".to_string(), "lab".to_string()]).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().computers_hidden, ["old-mac", "lab"], "written, in the order given");
        assert_eq!(lines_of(&text, "computers_hidden"), 1, "one key is written, never two:\n{text}");
        let back = apply(&text, &Pick::ComputersHidden(Vec::new()).changes()).unwrap();
        assert!(Config::parse(&back).unwrap().computers_hidden.is_empty(), "and every computer is listed again");
        assert_eq!(lines_of(&back, "computers_hidden"), 1, "the same key is changed in place:\n{back}");
    }
}

#[test]
fn the_template_names_each_key_among_the_keys_at_the_top() {
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line that begins {key}"));
    let icons = "# computer_icons = [\"devbox=bot\"]";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == icons).count(), 1, "{icons}");
    assert_eq!(Config::parse(&icons[2..]).unwrap().computer_icons, ["devbox=bot"], "its example reads as a list of entries");
    assert!(at("# computer_icons") < at("# [font]"), "a key of the top, not of a table");
    assert!(at("# ssh_agent_path") < at("# computer_icons"), "it stands after the keys that were there");
    let hidden = "# computers_hidden = [\"old-mac\"]";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == hidden).count(), 1, "{hidden}");
    assert_eq!(Config::parse(&hidden[2..]).unwrap().computers_hidden, ["old-mac"], "its example reads as a list of names");
    assert!(at("# computer_icons") < at("# computers_hidden") && at("# computers_hidden") < at("# [font]"), "after the first, and at the top too");
}

#[test]
fn the_reference_says_what_each_does() {
    let row = |key: &str| REFERENCE.lines().find(|line| line.starts_with(&format!("| `{key}` |"))).unwrap_or_else(|| panic!("the table has a row for {key}")).to_string();
    for word in ["`NAME=picture`", "`[[machine]]`", "`server`", "`laptop`", "`terminal`", "`globe`", "`bot`", "`zap`", "the first"] {
        assert!(row("computer_icons").contains(word), "the row of computer_icons in REFERENCE.md does not say {word}");
    }
    for word in ["`[[machine]]`", "a tab", "in front", "`Show in the tab list`"] {
        assert!(row("computers_hidden").contains(word), "the row of computers_hidden in REFERENCE.md does not say {word}");
    }
}
