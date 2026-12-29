//! `install_updates` (b3517, Rex Beta's `Install updates automatically`): whether an update that was downloaded and checked goes on by itself. On unless the file says `false`: a file that has no such
//! key has it on, and a person who wrote `false` keeps it off; a word that is not a yes or a no is a mistake of the file that leaves the rest of it as it is (the key stands at its default, on);
//! Settings writes it flat and changes it in place; the template and the reference name it at its default. What the window does with it is walked in `workspace/update_auto_window_tests.rs`.
//! Mended to the new fact (the key was off unless the file said `true`): each test that pinned the old default says the new one over its lines.

use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn an_update_goes_on_by_itself_unless_the_file_says_false() {
    assert!(Config::default().install_updates, "on in a config that was never written");
    assert!(Config::parse("").unwrap().install_updates, "and in an empty file");
    assert!(Config::parse("theme = \"dark\"\ncheck_updates = false\n").unwrap().install_updates, "and in a file that has other keys and not this one");
    assert!(Config::parse("install_updates = true\n").unwrap().install_updates, "install_updates = true");
    assert!(!Config::parse("install_updates = false\n").unwrap().install_updates, "install_updates = false is kept: a person who turned it off keeps it off");
}

#[test]
fn a_person_who_wrote_false_keeps_it_off_whatever_else_the_file_says() {
    for (file, on) in [
        ("install_updates = false\n", false),
        ("# the person's own words\ninstall_updates = false\ncheck_updates = true\ndownload_updates = true\n", false),
        ("check_updates = false\ninstall_updates = false\n", false),
        ("theme = \"dark\"\ninstall_updates = false\n\n[terminal]\nscrollback = 5000\n", false),
        ("check_updates = true\ndownload_updates = true\n", true),
        ("# install_updates = false\n", true),
    ] {
        let (config, left_out) = Config::parse_keeping_the_good_keys(file).unwrap_or_else(|error| panic!("{file:?}: {error}"));
        assert!(left_out.is_empty(), "{file:?}: {left_out:?}");
        assert_eq!(config.install_updates, on, "{file:?}");
    }
}

#[test]
fn a_value_that_is_not_a_yes_or_a_no_is_a_mistake_of_the_file_and_the_key_stands_at_its_default() {
    for value in ["\"yes\"", "\"on\"", "1", "\"true\"", "\"\"", "[true]"] {
        assert!(Config::parse(&format!("install_updates = {value}\n")).is_err(), "install_updates = {value}");
    }
    let text = "tabs = \"vertical\"\ninstall_updates = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density), (TabsLayout::Vertical, Density::Compact), "the rest of the file is kept");
    assert!(config.install_updates, "a word that is not read leaves the key at its default: on");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("install_updates"), "{left_out:?}");
}

// MENDED to the new fact (his b6167): the switch is gone, and the pick of the choice `Update automatically` writes the key; it writes the look too, at the value the look has, and nothing else.
#[test]
fn settings_writes_the_key_flat_and_changes_it_in_place_and_touches_nothing_else() {
    for start in [TEMPLATE, "theme = \"dark\"\ncheck_updates = false\n\n[terminal]\nscrollback = 5000\n", "install_updates = true\n"] {
        let before = Config::parse(start).unwrap();
        let install = |on| Pick::UpdateAutomation { check: before.check_updates(), download: None, install: Some(on) };
        // Off first: the default is on, so a write of `true` alone would show nothing of the write.
        let off = apply(start, &install(false).changes()).unwrap();
        let config = Config::parse(&off).unwrap();
        assert!(!config.install_updates, "written off:\n{off}");
        assert_eq!(config.check_updates(), before.check_updates(), "the look keeps its value: the pick writes it again as it is");
        assert_eq!(config.download_updates, before.download_updates, "nor is the download");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "nor is the rest of the file");
        assert_eq!(off.lines().filter(|line| line.trim_start().starts_with("install_updates")).count(), 1, "one key, never two:\n{off}");
        assert!(off.lines().any(|line| line.trim() == "install_updates = false"), "a plain no in the file:\n{off}");
        let table = off.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = off.lines().position(|line| line.trim_start().starts_with("install_updates")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{off}");
        let on = apply(&off, &install(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().install_updates, "and on again");
        assert!(on.lines().any(|line| line.trim() == "install_updates = true"), "a plain yes in the file:\n{on}");
        assert_eq!(on.lines().filter(|line| line.trim_start().starts_with("install_updates")).count(), 1, "the same key is changed in place:\n{on}");
    }
}

#[test]
fn the_template_and_the_reference_name_the_key_at_its_default() {
    let line = "# install_updates = true";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert!(Config::parse(&line[2..]).unwrap().install_updates, "the template's own line says what the default is");
    assert!(!TEMPLATE.contains("# install_updates = false"), "the old default is not left in the template");
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# download_updates") < at(line) && at(line) < at("# agent_update_return"), "it stands with the other keys of the updates, after the download");
    assert!(Config::parse(TEMPLATE).unwrap().install_updates, "the template's lines are comments: the default stands");
    // The wait that the comment names is the one the window keeps (`workspace::update_window::AWAY_AFTER`, pinned to the same words in `update_busy_tests`).
    let comment = &TEMPLATE[..at(line)];
    let comment = comment[comment.rfind("\n\n").map_or(0, |end| end + 2)..].replace("\n# ", " ");
    assert!(comment.contains("three minutes"), "the comment over the key does not say how long the person must have been away: {comment}");
    let row = crate::testkit::tree::read("docs/REFERENCE.md").lines().find(|row| row.starts_with("| `install_updates` |")).expect("the table has a row for install_updates");
    assert!(row.starts_with("| `install_updates` | `true` |"), "the row of install_updates in REFERENCE.md does not give `true` as the default: {row}");
    for word in ["`false`", "Windows"] {
        assert!(row.contains(word), "the row of install_updates in REFERENCE.md does not say {word}");
    }
    // The other row of the updates names the exception, so that a reader of it does not think nothing starts by itself.
    let download = crate::testkit::tree::read("docs/REFERENCE.md").lines().find(|row| row.starts_with("| `download_updates` |")).expect("the table has a row for download_updates");
    assert!(download.contains("`install_updates`"), "the row of download_updates does not name install_updates");
}
