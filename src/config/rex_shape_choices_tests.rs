//! `window_follows_list` (his A1046a) and `computers_only_online` (his A1046c): two switches of the file, both off unless it says `true`. A value that is not a yes or a no is a mistake of the file with its line, and
//! the rest of it is kept (the key is then off, as it was); one flat key at the top of the file when Settings writes it, and the same key changed in place; the template names each at its default among the keys
//! of the top; the reference says what each does and what it does not do. (The third word of `tabs_hide`, his A1046b, is read in `tabs_hide_tests.rs`.)

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// One key of the table: its name, how it is read from a config, and the choice that Settings writes for it (a named type, so that clippy's `type_complexity` has nothing to say).
type KeyRow = (&'static str, fn(&Config) -> bool, fn(bool) -> Pick);

/// The two keys, with how each is read from a config.
const KEYS: [KeyRow; 2] = [
    ("window_follows_list", |config| config.window_follows_list, Pick::WindowFollowsList),
    ("computers_only_online", |config| config.computers_only_online, Pick::ComputersOnlyOnline),
];

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn lines_of(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(key)).count()
}

#[test]
fn each_is_off_unless_the_file_says_true_and_a_yes_reads_back() {
    for (key, read, _) in KEYS {
        assert!(!read(&Config::default()), "{key}: off in a config that was never written");
        assert!(!read(&Config::parse("").unwrap()), "{key}: and in an empty file");
        assert!(read(&Config::parse(&format!("{key} = true\n")).unwrap()), "{key} = true");
        assert!(!read(&Config::parse(&format!("{key} = false\n")).unwrap()), "{key} = false");
        assert!(!read(&Config::parse("tabs = \"vertical\"\ntabs_hide = \"auto\"\n").unwrap()), "{key}: no other key turns it on");
    }
    let both = Config::parse("window_follows_list = true\ncomputers_only_online = true\n").unwrap();
    assert!(both.window_follows_list && both.computers_only_online, "each key is its own");
    let one = Config::parse("computers_only_online = true\n").unwrap();
    assert!(!one.window_follows_list && one.computers_only_online, "and one does not turn the other on");
}

#[test]
fn a_value_that_is_not_a_yes_or_a_no_is_a_mistake_of_the_file_and_the_key_is_off() {
    for (key, read, _) in KEYS {
        for value in ["\"yes\"", "\"on\"", "\"true\"", "1", "2", "\"\"", "[true]"] {
            assert!(Config::parse(&format!("{key} = {value}\n")).is_err(), "{key} = {value}");
        }
        let text = format!("tabs = \"vertical\"\n{key} = \"sometimes\"\ndensity = \"compact\"\n");
        let (config, left_out) = Config::parse_keeping_the_good_keys(&text).unwrap();
        assert_eq!((config.tabs, config.density), (TabsLayout::Vertical, Density::Compact), "{key}: the rest of the file is kept");
        assert!(!read(&config), "{key}: a word that is not read is off");
        assert_eq!(left_out.len(), 1, "{key}: {left_out:?}");
        assert_eq!(left_out[0].line, 2, "{key}: the line of the key that is left out: {left_out:?}");
        assert!(left_out[0].key.contains(key), "{key}: {left_out:?}");
    }
}

#[test]
fn settings_writes_one_flat_key_at_the_top_and_changes_it_in_place() {
    for (key, read, pick) in KEYS {
        for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
            let before = Config::parse(start).unwrap();
            let text = apply(start, &pick(true).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert!(read(&config), "{key}: written on");
            assert_eq!(config.tabs, before.tabs, "{key}: the layout of the tabs is not what it writes");
            assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "{key}: so is the rest of the file");
            assert_eq!(lines_of(&text, key), 1, "{key}: one key is written, never two:\n{text}");
            assert!(text.contains(&format!("{key} = true")), "{key}: a plain yes in the file:\n{text}");
            let table = text.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
            let at = text.lines().position(|line| line.trim_start().starts_with(key)).unwrap();
            assert!(at < table, "{key}: a key of the top, not of a table:\n{text}");
            let back = apply(&text, &pick(false).changes()).unwrap();
            assert!(!read(&Config::parse(&back).unwrap()), "{key}: and off again");
            assert_eq!(lines_of(&back, key), 1, "{key}: the same key is changed in place");
        }
    }
}

#[test]
fn the_other_key_is_not_touched_by_writing_one() {
    let start = "window_follows_list = true\ncomputers_only_online = true\n";
    let text = apply(start, &Pick::WindowFollowsList(false).changes()).unwrap();
    let config = Config::parse(&text).unwrap();
    assert!(!config.window_follows_list && config.computers_only_online, "{text}");
}

#[test]
fn the_template_names_each_key_at_its_default_among_the_keys_at_the_top() {
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line that begins {key}"));
    for (key, read, _) in KEYS {
        let line = format!("# {key} = false");
        assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
        assert!(!read(&Config::parse(&line[2..]).unwrap()), "{key}: the template's own line says what the default is");
        assert!(at(&format!("# {key}")) < at("# [font]"), "{key}: it is a key of the top, not of a table");
    }
    assert!(at("# secure_input_indication") < at("# window_follows_list"), "the two stand after the keys that were there");
}

#[test]
fn the_reference_says_what_each_does_and_does_not_do() {
    let row = |key: &str| REFERENCE.lines().find(|line| line.starts_with(&format!("| `{key}` |"))).unwrap_or_else(|| panic!("the table has a row for {key}")).to_string();
    for word in [
        "`false`",
        "never asked for less than 480 points",
        "less than 720 points",
        "full screen or maximised",
        "within 64 points",
        "never made wider than its screen",
        "list at the right edge",
        "`Resize the window with the tab list`",
    ] {
        assert!(row("window_follows_list").contains(word), "the row of window_follows_list in REFERENCE.md does not say {word}");
    }
    for word in [
        "`false`",
        "the computer in front",
        "any computer that has a tab in this window",
        "one quiet line at the foot",
        "`Only online`",
        "`Show only online computers`",
        "`Show every computer`",
    ] {
        assert!(row("computers_only_online").contains(word), "the row of computers_only_online in REFERENCE.md does not say {word}");
    }
}
