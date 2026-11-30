//! `tab_words` (his A1065a-b, b3317 and b3318): whether the tabs of the strip say in words how their agents stand, with the capsule after the name and the line that stands in the place of the name when an agent
//! asks. What the file does not say is on in a person's own window and off in a window that a script drives (b3914), a word that is not a switch costs that key and not the file, Settings writes the key at the
//! top of the file and changes it in place, the template has a line for it before its first table and the reference says what it does.

use super::*;
use crate::config_edit::{Change, Pick, Setting, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// The lines of a file that are the key itself (a line of the template that is commented out is not).
fn lines_of(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("tab_words")).count()
}

#[test]
fn what_the_file_does_not_say_is_on_in_a_persons_window_and_off_in_a_script_and_what_it_says_is_what_it_says() {
    assert_eq!(Config::default().tab_words, None, "the file's own words are the only thing that is stored");
    let own = OwnWindow::now();
    assert!(Config::default().tab_words(), "a person's own window has the words on its tabs");
    assert!(Config::parse("").unwrap().tab_words(), "and an empty file");
    assert!(!Config::parse("tab_words = false").unwrap().tab_words(), "unless the file says no");
    drop(own);
    let _script = OwnWindow::scripted();
    assert!(!Config::default().tab_words(), "a window that a script drives, and a unit test, have none");
    assert!(Config::parse("tab_words = true").unwrap().tab_words(), "unless the file says yes");
    assert!(Config::parse("tab_words = \"yes\"").is_err(), "a word that is not a switch is refused by the strict reader, not read as on");
}

#[test]
fn a_word_that_is_not_a_switch_costs_that_key_and_not_the_file() {
    let (config, left_out) = Config::parse_keeping_the_good_keys("tabs = \"vertical\"\ntab_words = \"always\"\nglass = true\n").unwrap();
    assert_eq!(config.tab_words, None, "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert!(left_out[0].key.contains("tab_words") && left_out[0].line == 2, "one line says which key and where: {left_out:?}");
}

#[test]
fn the_switch_is_a_key_at_the_top_that_the_settings_write_and_change_in_place() {
    assert_eq!(Pick::TabWords(true).changes(), [Change::Set { table: "", key: "tab_words", value: Setting::Bool(true) }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let on = apply(start, &Pick::TabWords(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert_eq!(config.tab_words, Some(true), "{on}");
        assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("tab_words = true")), "it stands among the keys before the first table:\n{on}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
        let off = apply(&on, &Pick::TabWords(false).changes()).unwrap();
        assert_eq!(Config::parse(&off).unwrap().tab_words, Some(false), "{off}");
        assert_eq!(lines_of(&off), 1, "turned off again it is the same line and not a new one:\n{off}");
    }
}

#[test]
fn the_template_has_one_line_for_the_key_before_its_first_table_and_it_is_the_default() {
    let lines: Vec<&str> = TEMPLATE.lines().filter(|line| line.starts_with("# tab_words = ")).collect();
    assert_eq!(lines, ["# tab_words = true"], "the template has one line for tab_words");
    let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
    let at = TEMPLATE.lines().position(|line| line.starts_with("# tab_words = ")).unwrap();
    assert!(at < first_table, "it stands before the first table of the template");
    assert_eq!(Config::parse(&lines[0][2..]).unwrap().tab_words, Some(true), "the template's line is the default of a person's own window");
}

#[test]
fn the_reference_tells_what_the_words_on_tabs_are() {
    let start = "| `tab_words` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for tab_words");
    for word in ["`true`", "not in front", "starts to wait", "five seconds", "in the place of", "thirty seconds", "a window that a script drives", "Settings, Appearance", "`Words on tabs`"] {
        assert!(row.contains(word), "the row of tab_words does not say {word}: {row}");
    }
}
