//! `tab_icon_tint` (b3324; Rex Beta's tint source for the mark of a tab): `off` unless the file says `accent` or `terminal`; the three words and no others (a word that is not one costs the key and not the file, with one line
//! that says where); one key at the top of the file when the setting writes it; the template and the reference say it with the same default.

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
fn it_is_off_unless_the_file_says_accent_or_terminal_and_each_word_reads_back() {
    assert_eq!(Config::default().tab_icon_tint, TabIconTint::Off);
    assert_eq!(Config::parse("").unwrap().tab_icon_tint, TabIconTint::Off);
    for (word, source) in [("off", TabIconTint::Off), ("accent", TabIconTint::Accent), ("terminal", TabIconTint::Terminal)] {
        let read = Config::parse(&format!("tab_icon_tint = \"{word}\"\n")).unwrap().tab_icon_tint;
        assert_eq!(read, source, "{word}");
        assert_eq!(read.word(), word, "the word that is written is the word that was read");
    }
    assert_eq!(Config::parse("tab_icon_colour = \"never\"\n").unwrap().tab_icon_tint, TabIconTint::Off, "the rule of the colour is the other key's and tints nothing");
    assert_eq!(Config::parse("agent_icons = \"colour\"\n").unwrap().tab_icon_tint, TabIconTint::Off, "nor does the look of the agents' icons");
}

#[test]
fn a_word_that_is_not_one_of_the_three_is_refused_by_the_strict_reader() {
    for word in ["on", "Accent", "TERMINAL", "colour", "", "yes", "theme", "none", "auto"] {
        assert!(Config::parse(&format!("tab_icon_tint = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("tab_icon_tint = true").is_err(), "a yes or a no is not a word of it");
}

#[test]
fn a_wrong_word_for_tab_icon_tint_costs_that_key_and_not_the_file() {
    let (config, problem) = load("tab-icon-tint-bad", "tabs = \"vertical\"\ntab_icon_tint = \"sometimes\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("tab_icon_tint") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert_eq!(config.tab_icon_tint, TabIconTint::Off, "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_writes_one_key_at_the_top_whatever_the_file_has_and_nothing_else_moves() {
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for source in [TabIconTint::Off, TabIconTint::Accent, TabIconTint::Terminal] {
        let pick = Pick::TabIconTint(source);
        assert_eq!(pick.changes(), [Change::Set { table: "", key: "tab_icon_tint", value: Setting::Text(source.word().to_string()) }]);
        for start in [TEMPLATE, own_agents, ""] {
            let before = Config::parse(start).unwrap();
            let written = apply(start, &pick.changes()).unwrap();
            let config = Config::parse(&written).unwrap();
            assert_eq!(config.tab_icon_tint, source, "{written}");
            let line = format!("tab_icon_tint = \"{}\"", source.word());
            assert!(written.lines().take_while(|line| !line.starts_with('[')).any(|found| found == line), "{written}");
            assert_eq!(written.lines().filter(|found| found.starts_with("tab_icon_tint")).count(), 1, "one key is written, never two: {written}");
            assert_eq!((config.tab_icon_colour, config.agent_icons, config.shell_icons), (before.tab_icon_colour, before.agent_icons, before.shell_icons), "the other keys of the icons are as they were");
            assert_eq!(config.agents.len(), before.agents.len(), "the agents are as they were:\n{written}");
            let back = apply(&written, &Pick::TabIconTint(TabIconTint::Off).changes()).unwrap();
            assert_eq!(Config::parse(&back).unwrap().tab_icon_tint, TabIconTint::Off);
            assert_eq!(back.lines().filter(|found| found.starts_with("tab_icon_tint")).count(), 1, "the same key is changed in place: {back}");
        }
    }
}

#[test]
fn the_template_and_the_reference_say_the_key_with_its_default() {
    let lines: Vec<&str> = TEMPLATE.lines().filter(|line| line.starts_with("# tab_icon_tint = ")).collect();
    assert_eq!(lines, ["# tab_icon_tint = \"off\""], "the template has one line for the key, with what a tab icon has always been");
    assert_eq!(Config::parse(&lines[0][2..]).unwrap().tab_icon_tint, TabIconTint::default(), "the template's line is the default");
    let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
    assert!(TEMPLATE.lines().position(|line| line.starts_with("# tab_icon_tint = ")).unwrap() < first_table, "the key stands before the first table of the template");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `tab_icon_tint` |")).expect("docs/REFERENCE.md has a row for tab_icon_tint");
    assert!(row.starts_with("| `tab_icon_tint` | `\"off\"` |"), "the row has the default: {row}");
    for word in ["`off`", "`accent`", "`terminal`", "tab_icon_colour", "Settings, Appearance"] {
        assert!(row.contains(word), "the row does not say {word}: {row}");
    }
}
