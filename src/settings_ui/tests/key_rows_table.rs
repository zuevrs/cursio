//! The table of the rows that the settings of the general file are told on (`rows_of_keys.tsv`), held to the settings that a list may hold and to the rows of the table of doors: read from text,
//! with no window.

use super::*;
use crate::settings_ui::visits::changes::GENERAL;
use crate::settings_ui::rows_of_keys::{Told, lines, told};

fn id_of(table: &str, key: &str) -> String {
    if table.is_empty() { key.to_string() } else { format!("{table}.{key}") }
}

#[test]
fn every_setting_that_a_list_may_hold_has_a_line_and_every_line_names_one() {
    let allowed: Vec<String> = GENERAL.iter().flat_map(|(table, keys)| keys.iter().map(move |key| id_of(table, key))).collect();
    let said: Vec<&str> = lines().iter().map(|(id, _)| *id).collect();
    let without: Vec<&String> = allowed.iter().filter(|id| !said.contains(&id.as_str())).collect();
    assert!(without.is_empty(), "no line for {without:?}: say the row that tells each, or a dash");
    let unknown: Vec<&&str> = said.iter().filter(|id| !allowed.iter().any(|known| known == *id)).collect();
    assert!(unknown.is_empty(), "lines that name no setting that a list may hold: {unknown:?}");
    for (at, id) in said.iter().enumerate() {
        assert!(!said[..at].contains(id), "{id} has two lines");
    }
}

#[test]
fn a_setting_is_found_by_its_table_and_its_key_and_by_nothing_that_only_ends_alike() {
    assert_eq!(told("", "show_status_bar"), Some(Told::On("Status bar")));
    assert_eq!(told("notifications", "bell"), Some(Told::On("Bell banner")));
    assert_eq!(told("", "list_sort"), Some(Told::Nowhere), "a dash is a setting that no row writes");
    assert_eq!(told("terminal", "show_status_bar"), None, "the table of a key is part of its name");
    assert_eq!(told("", "bell"), None, "and so is the lack of one");
    assert_eq!(told("notification", "bell"), None, "a table that only begins as another is not that table");
    assert_eq!(told("", "no_such_setting"), None);
}

#[test]
fn every_title_that_a_line_names_is_a_row_of_the_table_of_doors() {
    let titles: Vec<&str> = rows::doors().iter().map(|door| door.title).collect();
    for (id, title) in lines() {
        assert!(*title == "-" || titles.contains(title), "{id} goes to {title:?}, which no door has: the row was renamed, or the line is wrong");
    }
}

#[test]
fn an_older_key_goes_to_the_row_of_the_key_that_took_its_place() {
    let mut seen = 0;
    for entry in crate::setting_cli::entries() {
        for &(table, key) in crate::setting_cli::older_keys(entry) {
            seen += 1;
            assert_eq!(told(table, key), told(entry.table, entry.key), "{} and the older {}", id_of(entry.table, entry.key), id_of(table, key));
            assert!(told(table, key).is_some(), "{} has no line", id_of(table, key));
        }
    }
    assert!(seen >= 5, "the older keys of the table of settings are read: {seen}");
}

#[test]
fn the_settings_that_no_row_writes_are_few_and_each_says_why() {
    let nowhere: Vec<&str> = lines().iter().filter(|(_, title)| *title == "-").map(|(id, _)| *id).collect();
    assert_eq!(nowhere, ["list_sort", "eye_group", "thinking_summaries"]);
    let text = include_str!("../rows_of_keys.tsv");
    for id in &nowhere {
        let at = text.lines().position(|line| line.split_once('\t').is_some_and(|(first, _)| first == *id)).expect("it has a line");
        assert!(text.lines().nth(at - 1).is_some_and(|line| line.starts_with("# ")), "{id} stands under a remark that says why no row writes it");
    }
}
