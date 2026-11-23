//! `tab_icon_count` (b3483; Rex Beta's `Tab Icon Count`): how many pane icons a tab shows at the most, from one to five, three unless the file says another number (the stack of cards has always had three). A number outside
//! the range is read as the nearest end of it, a word or a fraction costs the key and not the file, one key at the top of the file when the setting writes it, and the template and the reference say it.

use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Change, Pick, Setting, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// `text` as the config file of a folder of its own, read the way the window reads it.
fn load(name: &str, text: &str) -> (Config, Option<String>) {
    let dir = kit::folder(name);
    let path = dir.join("config.toml");
    std::fs::write(&path, text).unwrap();
    let read = Config::load_from(&path);
    let _ = std::fs::remove_dir_all(&dir);
    read
}

#[test]
fn it_is_three_unless_the_file_says_a_number_from_one_to_five() {
    assert_eq!(Config::default().tab_icon_count, TabIconCount(3));
    assert_eq!(Config::parse("").unwrap().tab_icon_count, TabIconCount(3));
    assert_eq!(Config::parse("tabs = \"vertical\"\n").unwrap().tab_icon_count, TabIconCount(3), "the layout of the tabs does not change it");
    for cards in TabIconCount::LEAST..=TabIconCount::MOST {
        assert_eq!(Config::parse(&format!("tab_icon_count = {cards}\n")).unwrap().tab_icon_count, TabIconCount(cards));
    }
}

#[test]
fn a_number_outside_the_range_is_the_nearest_end_and_a_word_or_a_fraction_is_refused_by_the_strict_reader() {
    assert_eq!(Config::parse("tab_icon_count = 9\n").unwrap().tab_icon_count, TabIconCount(TabIconCount::MOST));
    assert_eq!(Config::parse("tab_icon_count = 0\n").unwrap().tab_icon_count, TabIconCount(TabIconCount::LEAST));
    assert_eq!(Config::parse("tab_icon_count = -100\n").unwrap().tab_icon_count, TabIconCount(TabIconCount::LEAST));
    for text in ["tab_icon_count = \"three\"", "tab_icon_count = 2.5", "tab_icon_count = true", "tab_icon_count = \"3\""] {
        assert!(Config::parse(text).is_err(), "{text}");
    }
}

#[test]
fn a_wrong_value_for_tab_icon_count_costs_that_key_and_not_the_file() {
    let (config, problem) = load("tab-icon-count-bad", "tabs = \"vertical\"\ntab_icon_count = \"many\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("tab_icon_count") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert_eq!(config.tab_icon_count, TabIconCount(3), "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_steps_of_the_stepper_go_one_at_a_time_and_stop_at_the_ends() {
    let mut at = TabIconCount(TabIconCount::LEAST);
    assert_eq!(at.stepped(false), at, "nothing is under the least");
    for cards in TabIconCount::LEAST + 1..=TabIconCount::MOST {
        at = at.stepped(true);
        assert_eq!(at, TabIconCount(cards));
    }
    assert_eq!(at.stepped(true), at, "nothing is over the most");
    assert_eq!(at.stepped(false), TabIconCount(TabIconCount::MOST - 1));
    assert_eq!(TabIconCount(4).shown(), "4", "the stepper says the number");
    assert_eq!(TabIconCount(5).cards(), 5);
    assert_eq!(TabIconCount(1).cards(), 1);
}

#[test]
fn the_pick_writes_one_key_at_the_top_whatever_the_file_has_and_nothing_else_moves() {
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for cards in [1, 2, 4, 5] {
        let pick = Pick::TabIconCount(cards);
        assert_eq!(pick.changes(), [Change::Set { table: "", key: "tab_icon_count", value: Setting::Int(i64::from(cards)) }]);
        for start in [TEMPLATE, own_agents, ""] {
            let before = Config::parse(start).unwrap();
            let written = apply(start, &pick.changes()).unwrap();
            let config = Config::parse(&written).unwrap();
            assert_eq!(config.tab_icon_count, TabIconCount(cards), "{written}");
            assert!(written.lines().take_while(|line| !line.starts_with('[')).any(|found| found == format!("tab_icon_count = {cards}")), "{written}");
            assert_eq!(written.lines().filter(|found| found.starts_with("tab_icon_count")).count(), 1, "one key is written, never two: {written}");
            assert_eq!((config.tabs, config.agent_icons), (before.tabs, before.agent_icons), "the layout of the tabs and the look of the icons are as they were");
            assert_eq!(config.agents.len(), before.agents.len(), "the agents are as they were:\n{written}");
            let back = apply(&written, &Pick::TabIconCount(3).changes()).unwrap();
            assert_eq!(Config::parse(&back).unwrap().tab_icon_count, TabIconCount(3));
            assert_eq!(back.lines().filter(|found| found.starts_with("tab_icon_count")).count(), 1, "the same key is changed in place: {back}");
        }
    }
    let past = apply("", &Pick::TabIconCount(40).changes()).unwrap();
    assert_eq!(Config::parse(&past).unwrap().tab_icon_count, TabIconCount(TabIconCount::MOST), "a number past the end is written as the end that it is read as");
}

#[test]
fn the_template_and_the_reference_say_the_key_with_its_default() {
    let lines: Vec<&str> = TEMPLATE.lines().filter(|line| line.starts_with("# tab_icon_count = ")).collect();
    assert_eq!(lines, ["# tab_icon_count = 3"], "the template has one line for the key, with the number that a tab has always had");
    assert_eq!(Config::parse(&lines[0][2..]).unwrap().tab_icon_count, TabIconCount::default(), "the template's line is the default");
    let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
    assert!(TEMPLATE.lines().position(|line| line.starts_with("# tab_icon_count = ")).unwrap() < first_table, "the key stands before the first table of the template");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `tab_icon_count` |")).expect("docs/REFERENCE.md has a row for tab_icon_count");
    assert!(row.starts_with("| `tab_icon_count` | `3` |"), "the row has the default: {row}");
    for word in ["from `1` to `5`", "list", "strip", "Settings, Appearance"] {
        assert!(row.contains(word), "the row does not say {word:?}: {row}");
    }
}
