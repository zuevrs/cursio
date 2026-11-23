//! `log_level` (b3638, after Rex Beta's `Set Log Level`): what the libraries under the window say, kept in the window's own log from a level on. It is `off` unless the file names a level; a word that is no level is a
//! mistake of the file with its line (the key is then off and the rest of the file is kept); Settings writes one flat key at the top and changes it in place; the template names it at its default among the keys of
//! the top; and the reference says what it keeps and what it leaves out.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn lines_of(text: &str) -> Vec<&str> {
    text.lines().filter(|line| line.trim_start().starts_with("log_level")).collect()
}

#[test]
fn it_is_off_unless_the_file_names_a_level_and_each_level_reads_back() {
    assert_eq!(Config::default().log_level, LogLevel::Off);
    assert_eq!(Config::parse("").unwrap().log_level, LogLevel::Off);
    for (word, level) in [("off", LogLevel::Off), ("error", LogLevel::Error), ("warn", LogLevel::Warn), ("info", LogLevel::Info)] {
        assert_eq!(Config::parse(&format!("log_level = \"{word}\"\n")).unwrap().log_level, level, "{word}");
        assert_eq!(level.word(), word);
    }
}

#[test]
fn a_word_that_is_no_level_is_a_mistake_of_the_file_and_the_key_is_off() {
    // The levels below `info` are not offered: a library says them many times a second, and the log is a file of 256 KB.
    for value in ["\"loud\"", "\"debug\"", "\"trace\"", "\"\"", "true", "3"] {
        assert!(Config::parse(&format!("log_level = {value}\n")).is_err(), "log_level = {value}");
    }
    let (config, left_out) = Config::parse_keeping_the_good_keys("tabs = \"vertical\"\nlog_level = \"debug\"\ndensity = \"compact\"\n").unwrap();
    assert_eq!((config.tabs, config.density, config.log_level), (TabsLayout::Vertical, Density::Compact, LogLevel::Off), "the rest of the file is kept");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
}

#[test]
fn settings_writes_one_flat_key_and_changes_it_in_place() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::LogLevel(LogLevel::Warn).changes()).unwrap();
        assert_eq!(lines_of(&text), ["log_level = \"warn\""], "{text}");
        let table = text.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = text.lines().position(|line| line.trim_start().starts_with("log_level")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{text}");
        let after = Config::parse(&text).unwrap();
        assert_eq!(after.log_level, LogLevel::Warn);
        assert_eq!(Config { log_level: LogLevel::Off, ..after }, before, "nothing else moved: {text}");
        let again = apply(&text, &Pick::LogLevel(LogLevel::Info).changes()).unwrap();
        assert_eq!(lines_of(&again), ["log_level = \"info\""], "{again}");
        assert_eq!(Config::parse(&again).unwrap().log_level, LogLevel::Info);
    }
}

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    let line = "# log_level = \"off\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).expect(key);
    assert!(at("# sidebar_swipe") < at(line), "it follows the keys that stood before it");
    assert!(at(line) < at("# [terminal]"), "and it is a key of the top, not of a table");
}

#[test]
fn the_reference_says_what_is_kept_and_what_is_left_out() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `log_level` |")).expect("the table has a row for log_level");
    for word in ["`\"off\"`", "`error`", "`warn`", "`info`", "window.log", "256 KB"] {
        assert!(row.contains(word), "the row does not say {word}: {row}");
    }
}
