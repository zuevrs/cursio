//! `shell_icons = "ink"` (b3482; Rex Beta's `Shell icon theme`: Default, Use theme, Use theme accent): the key already has `drawn` (his Default), `plain` and `themed` (his Use theme accent, b3173); `ink` is the fourth word,
//! at the END of the words (the number of a word that was there does not move), the picture of a program in the text colour of the Terminal. It is read and written as the others are, a word that is none of the four costs the
//! key and not the file, and the template and the reference name it.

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
fn the_key_has_four_words_in_the_order_they_were_given_and_each_reads_back_by_its_own() {
    assert_eq!(Config::default().shell_icons, ShellIcons::Drawn);
    assert_eq!(Config::parse("").unwrap().shell_icons, ShellIcons::Drawn, "an empty file draws the programs as it always did");
    let words = [("drawn", ShellIcons::Drawn), ("plain", ShellIcons::Plain), ("themed", ShellIcons::Themed), ("ink", ShellIcons::Ink)];
    for (number, (word, icons)) in words.into_iter().enumerate() {
        let read = Config::parse(&format!("shell_icons = \"{word}\"\n")).unwrap().shell_icons;
        assert_eq!(read, icons, "{word}");
        assert_eq!(read.word(), word, "the word that is written is the word that was read");
        assert_eq!(icons as usize, number, "the numbers of the older words did not move, and the new one is the next: the marks keep the number");
    }
    for word in ["Ink", "INK", "theme", "text", "terminal", ""] {
        assert!(Config::parse(&format!("shell_icons = \"{word}\"")).is_err(), "{word:?}");
    }
}

#[test]
fn a_wrong_word_for_shell_icons_still_costs_that_key_and_not_the_file() {
    let (config, problem) = load("shell-icons-ink-bad", "tabs = \"vertical\"\nshell_icons = \"inky\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("shell_icons") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert_eq!(config.shell_icons, ShellIcons::Drawn, "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
    let (config, problem) = load("shell-icons-ink-good", "tabs = \"vertical\"\nshell_icons = \"ink\"\nglass = true\n");
    assert_eq!(problem, None, "ink is read without a word of complaint");
    assert_eq!(config.shell_icons, ShellIcons::Ink);
}

#[test]
fn the_pick_of_ink_writes_one_key_at_the_top_whatever_the_file_has_and_nothing_else_moves() {
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    let pick = Pick::ShellIcons(ShellIcons::Ink);
    assert_eq!(pick.changes(), [Change::Set { table: "", key: "shell_icons", value: Setting::Text("ink".to_string()) }]);
    for start in [TEMPLATE, own_agents, ""] {
        let before = Config::parse(start).unwrap();
        let written = apply(start, &pick.changes()).unwrap();
        let config = Config::parse(&written).unwrap();
        assert_eq!(config.shell_icons, ShellIcons::Ink, "{written}");
        assert!(written.lines().take_while(|line| !line.starts_with('[')).any(|found| found == "shell_icons = \"ink\""), "{written}");
        assert_eq!(written.lines().filter(|found| found.starts_with("shell_icons")).count(), 1, "one key is written, never two: {written}");
        assert_eq!((config.tab_icon_colour, config.agent_icons), (before.tab_icon_colour, before.agent_icons), "the other keys of the icons are as they were");
        assert_eq!(config.agents.len(), before.agents.len(), "the agents are as they were:\n{written}");
        let back = apply(&written, &Pick::ShellIcons(ShellIcons::Themed).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().shell_icons, ShellIcons::Themed);
        assert_eq!(back.lines().filter(|found| found.starts_with("shell_icons")).count(), 1, "the same key is changed in place: {back}");
    }
}

#[test]
fn the_template_and_the_reference_name_the_fourth_word() {
    let at = TEMPLATE.lines().position(|line| line.starts_with("# shell_icons = ")).expect("the template has the key");
    assert_eq!(TEMPLATE.lines().nth(at), Some("# shell_icons = \"drawn\""), "and its default is as it was");
    let before: Vec<&str> = TEMPLATE.lines().take(at).collect();
    let paragraph: Vec<&str> = before.iter().rev().take_while(|line| !line.is_empty()).copied().collect();
    assert!(paragraph.iter().any(|line| line.contains("ink")), "the paragraph over the key names the word: {paragraph:?}");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `shell_icons` |")).expect("docs/REFERENCE.md has a row for shell_icons");
    for word in ["`\"drawn\"`", "`plain`", "`themed`", "`ink`", "Settings, Appearance"] {
        assert!(row.contains(word), "the row of shell_icons does not say {word}: {row}");
    }
}
