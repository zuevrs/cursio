//! The doors of the palette to the rows of the settings pages (b3180): a line for a row, found by the name of the row, never listed at rest, listed by `set ` with the switches, and told
//! apart from the other lines by the page that it is on.

use super::*;
use crate::settings_ui::Page;

fn nothing_picked() -> One {
    One { sources: Sources::default(), recent: Vec::new() }
}

fn door(page: Page, page_title: &str, title: &'static str, group: Option<&'static str>) -> Entry {
    Entry::setting_row(page, page_title, title, group)
}

fn entries() -> Vec<Entry> {
    let mut entries: Vec<Entry> = [Command::NewTab, Command::SplitRight].map(Entry::command).to_vec();
    entries.push(door(Page::Terminal, "Terminal", "Ligatures", None));
    entries.push(door(Page::Terminal, "Terminal", "Line height", None));
    entries.push(door(Page::Terminal, "Terminal", "History file", Some("terminal-history")));
    entries.push(door(Page::Appearance, "Appearance", "Theme", None));
    entries
}

fn titles(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|row| row.entry.title.as_str()).collect()
}

#[test]
fn a_door_is_a_command_of_the_settings_that_says_its_page_and_is_quiet_at_rest() {
    let entry = door(Page::Terminal, "Terminal", "Ligatures", None);
    assert_eq!(entry.title, "Ligatures");
    assert!(entry.detail.as_deref().is_some_and(|detail| detail.contains("Terminal")), "the line under the row says the page, as the switches do: {:?}", entry.detail);
    assert_eq!(entry.choice, Choice::SettingRow { page: Page::Terminal, title: "Ligatures", group: None });
    assert!(entry.choice.is_setting(), "`set ` lists it");
    assert!(entry.choice.quiet_at_rest(), "and nothing typed does not");
    assert_eq!(entry.choice.kind(), Some(Kind::Command));
    assert_eq!(entry.choice.key().as_deref(), Some("setting-row:terminal:Ligatures"));
    assert_eq!(door(Page::Appearance, "Appearance", "Size", None).choice.key(), Some("setting-row:appearance:Size".to_string()));
    assert_ne!(
        door(Page::Terminal, "Terminal", "Size", None).choice.key(),
        door(Page::Appearance, "Appearance", "Size", None).choice.key(),
        "two rows of one title on two pages are two doors"
    );
}

#[test]
fn the_name_of_a_row_finds_its_door_among_the_commands_and_nothing_typed_lists_none() {
    let entries = entries();
    let rows = search(&entries, &nothing_picked(), Narrow::All, "ligatures");
    let first = rows.iter().find(|row| row.group == Kind::Command.heading()).map(|row| row.entry.title.as_str());
    assert_eq!(first, Some("Ligatures"), "{:?}", titles(&rows));
    let rows = search(&entries, &nothing_picked(), Narrow::All, "");
    assert!(!titles(&rows).iter().any(|title| ["Ligatures", "Line height", "History file", "Theme"].contains(title)), "at rest the commands are the ones a person knows: {:?}", titles(&rows));
}

#[test]
fn set_lists_the_doors_with_the_switches_and_words_after_it_find_one_by_its_name() {
    let entries = entries();
    let rows = search(&entries, &nothing_picked(), Narrow::Settings, "");
    assert_eq!(titles(&rows), ["Ligatures", "Line height", "History file", "Theme"], "every door, in the order the table has them, and no command that is not a setting");
    let rows = search(&entries, &nothing_picked(), Narrow::Settings, "line");
    assert_eq!(titles(&rows).first().copied(), Some("Line height"), "{:?}", titles(&rows));
    let (narrow, rows) = rows_for(&entries, &nothing_picked(), "set ligatures");
    assert_eq!((narrow, titles(&rows)), (Narrow::Settings, vec!["Ligatures"]));
}

#[test]
fn the_page_under_a_door_is_not_a_word_that_finds_it_and_the_name_of_the_row_is() {
    let entries = entries();
    let rows = search(&entries, &nothing_picked(), Narrow::All, "terminal");
    assert!(!titles(&rows).iter().any(|title| ["Ligatures", "Line height", "History file"].contains(title)), "a row is found by its own name, not by its page: {:?}", titles(&rows));
    let rows = search(&entries, &nothing_picked(), Narrow::All, "history file");
    assert!(titles(&rows).contains(&"History file"), "{:?}", titles(&rows));
}
