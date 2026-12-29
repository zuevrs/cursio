//! `terminal.recent_paths`, whether `Insert recent path...` lists the paths that the commands that were run named: on for a file that says nothing, read as a plain true or false,
//! one key under `[terminal]` when the setting writes it, and the template and the reference that carry the key. What the list is made of with it on and off is
//! `workspace/recent_paths_window_tests.rs`.

use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn a_file_that_says_nothing_lists_the_paths_of_the_commands_and_a_false_turns_it_off() {
    for text in ["", "[terminal]\nscrollback = 500\n", TEMPLATE] {
        assert!(Config::parse(text).unwrap().terminal.recent_paths, "{text:?}");
    }
    assert!(Config::default().terminal.recent_paths);
    let off = Config::parse("[terminal]\nrecent_paths = false\nscrollback = 500\n").unwrap().terminal;
    assert!(!off.recent_paths && off.scrollback == 500, "the keys beside it are read");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("recent_paths ") || line.trim_start().starts_with("recent_paths=")).count()
}

#[test]
fn the_setting_writes_one_key_under_terminal_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[terminal]\nscrollback = 500\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::RecentPaths(false).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert!(!config.terminal.recent_paths);
        assert_eq!((config.terminal.scrollback, config.terminal.suggest), (before.terminal.scrollback, before.terminal.suggest), "the terminal is as it was");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        let back = apply(&text, &Pick::RecentPaths(true).changes()).unwrap();
        assert!(Config::parse(&back).unwrap().terminal.recent_paths);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_template_and_the_reference_name_the_key_and_the_line_of_the_template_is_valid_when_it_is_turned_on() {
    let line = TEMPLATE.lines().find(|line| line.starts_with("# recent_paths = ")).expect("recent_paths is in the template");
    let table = TEMPLATE.find("[terminal]").expect("the template has the table");
    assert!(TEMPLATE.find(line).unwrap() > table, "the key is in the [terminal] table");
    // The line as a person turns it on: the `# ` taken off.
    let terminal = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap().terminal;
    assert!(terminal.recent_paths, "{line}");
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the [terminal] row of docs/REFERENCE.md");
    assert!(row.contains("`recent_paths`"), "docs/REFERENCE.md names the key: {row}");
}
