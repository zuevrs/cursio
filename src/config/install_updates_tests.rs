//! `install_updates` (b3517, Rex Beta's `Install updates automatically`): whether an update that was downloaded and checked goes on by itself. Off unless the file says `true`; a word that is not a
//! yes or a no is a mistake of the file that leaves the rest of it as it is (the key stays off); Settings writes one flat key and changes it in place; the template and the reference name it at its
//! default. What the window does with it is walked in `workspace/update_auto_window_tests.rs`.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn nothing_goes_on_by_itself_unless_the_file_says_true() {
    assert!(!Config::default().install_updates, "off in a config that was never written");
    assert!(!Config::parse("").unwrap().install_updates, "and in an empty file");
    assert!(Config::parse("install_updates = true\n").unwrap().install_updates, "install_updates = true");
    assert!(!Config::parse("install_updates = false\n").unwrap().install_updates, "install_updates = false");
}

#[test]
fn a_value_that_is_not_a_yes_or_a_no_is_a_mistake_of_the_file_and_the_key_stays_off() {
    for value in ["\"yes\"", "\"on\"", "1", "\"true\"", "\"\"", "[true]"] {
        assert!(Config::parse(&format!("install_updates = {value}\n")).is_err(), "install_updates = {value}");
    }
    let text = "tabs = \"vertical\"\ninstall_updates = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density), (TabsLayout::Vertical, Density::Compact), "the rest of the file is kept");
    assert!(!config.install_updates, "a word that is not read leaves the key as it was: off");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("install_updates"), "{left_out:?}");
}

#[test]
fn settings_writes_one_flat_key_and_changes_it_in_place_and_touches_nothing_else() {
    for start in [TEMPLATE, "theme = \"dark\"\ncheck_updates = false\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let on = apply(start, &Pick::InstallUpdates(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(config.install_updates, "written on:\n{on}");
        assert_eq!(config.check_updates, before.check_updates, "the look is not what it writes");
        assert_eq!(config.download_updates, before.download_updates, "nor is the download");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "nor is the rest of the file");
        assert_eq!(on.lines().filter(|line| line.trim_start().starts_with("install_updates")).count(), 1, "one key, never two:\n{on}");
        assert!(on.contains("install_updates = true"), "a plain yes in the file:\n{on}");
        let table = on.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = on.lines().position(|line| line.trim_start().starts_with("install_updates")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{on}");
        let off = apply(&on, &Pick::InstallUpdates(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().install_updates, "and off again");
        assert_eq!(off.lines().filter(|line| line.trim_start().starts_with("install_updates")).count(), 1, "the same key is changed in place:\n{off}");
    }
}

#[test]
fn the_template_and_the_reference_name_the_key_at_its_default() {
    let line = "# install_updates = false";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert!(!Config::parse(&line[2..]).unwrap().install_updates, "the template's own line says what the default is");
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# download_updates") < at(line) && at(line) < at("# agent_update_return"), "it stands with the other keys of the updates, after the download");
    assert!(!Config::parse(TEMPLATE).unwrap().install_updates, "the template's lines are comments: the default stands");
    let row = REFERENCE.lines().find(|row| row.starts_with("| `install_updates` |")).expect("the table has a row for install_updates");
    for word in ["`false`", "Windows"] {
        assert!(row.contains(word), "the row of install_updates in REFERENCE.md does not say {word}");
    }
    // The other row of the updates names the exception, so that a reader of it does not think nothing starts by itself.
    let download = REFERENCE.lines().find(|row| row.starts_with("| `download_updates` |")).expect("the table has a row for download_updates");
    assert!(download.contains("`install_updates`"), "the row of download_updates does not name install_updates");
}
