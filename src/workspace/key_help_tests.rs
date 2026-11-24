//! The page of keys (b3579, `key_help.rs`): `Show keyboard shortcuts` lists each key that the window has, under the heading of the group of its row of the key table, and the key of that
//! command opens it from anywhere. Nothing here pins a word of the window: the headings and the rows are those of the table, read as the script reads them.

use super::key_help::key_help_rows;
use super::palette_scene_tests::{find_command, list_is_open, open, palette_says, press, type_words};
use crate::keymap::live;
use crate::keymap::table::{Group, ROWS};
use crate::palette::{Choice, Command};
use gpui_kit::TestAppContext;

fn id_of(entry: &crate::palette::Entry) -> &'static str {
    match entry.choice {
        Choice::KeyHelp(id) => id,
        ref other => panic!("a row of the page of keys is a key, not {other:?}"),
    }
}

#[test]
fn the_page_lists_each_key_the_window_has_once_under_the_group_of_its_row_in_the_order_of_the_table() {
    let mut want: Vec<(&str, &str)> = Vec::new();
    for group in Group::ALL {
        for row in ROWS.iter().filter(|row| row.group == group && live::hint(row.id).is_some()) {
            want.push((row.id, tr!(group.words())));
        }
    }
    let got: Vec<(&str, &str)> = key_help_rows().iter().map(|(entry, heading)| (id_of(entry), *heading)).collect();
    assert!(got.len() > 20, "the window has more than twenty keys: {}", got.len());
    assert_eq!(got, want, "every row that has a key, in the order of the table, with the heading of its group");
}

#[test]
fn the_page_lists_its_own_key_and_each_row_is_found_by_the_keys_it_shows() {
    let rows = key_help_rows();
    assert!(rows.iter().any(|(entry, _)| id_of(entry) == "show-keyboard-shortcuts"), "the page names the key that opens it");
    for (entry, _) in &rows {
        let keys = live::hint(id_of(entry)).expect("a row of the page has a key");
        assert_eq!(entry.keywords, keys, "{}: found by the keys it shows", id_of(entry));
    }
}

#[gpui_kit::test]
fn the_command_opens_the_page_with_a_heading_for_each_group_and_the_words_of_a_row_find_it(cx: &mut TestAppContext) {
    let o = open(cx, "");
    find_command(cx, &o, Command::ShowKeyboardShortcuts);
    press(cx, &o, "enter");
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: keys"), "the page of keys: {said}");
    assert!(said.contains(&format!("== {}", tr!(Group::Tabs.words()))), "at rest the page has the heading of each group: {said}");
    // The words of a row find it, and then the headings are not wanted: what is found is a short list of keys.
    let row = ROWS.iter().find(|row| row.group == Group::Tabs && live::hint(row.id).is_some()).expect("a row of the first group");
    type_words(cx, &o, &tr!(row.words).to_lowercase());
    let found = palette_says(cx, &o);
    assert!(found.contains(&format!("[{}, ", row.id)), "the row is found by its words: {found}");
    assert!(!found.contains("== "), "a short list of what was found has no headings: {found}");
}

#[gpui_kit::test]
fn return_on_a_row_closes_the_page_and_does_nothing_else(cx: &mut TestAppContext) {
    let o = open(cx, "");
    find_command(cx, &o, Command::ShowKeyboardShortcuts);
    press(cx, &o, "enter");
    assert!(list_is_open(cx, &o));
    press(cx, &o, "enter");
    assert!(!list_is_open(cx, &o), "Return leaves the page");
    assert!(o.heard.borrow().is_empty(), "and writes nothing: {:?}", o.heard.borrow());
}

#[gpui_kit::test]
fn the_key_of_the_command_opens_the_page_from_the_window_and_the_same_key_closes_it_again(cx: &mut TestAppContext) {
    let o = open(cx, "");
    assert!(!list_is_open(cx, &o));
    let keys = ROWS.iter().find(|row| row.id == "show-keyboard-shortcuts").expect("the row of the table").binds[0].chords[0];
    press(cx, &o, keys);
    assert!(palette_says(cx, &o).starts_with("palette: keys"), "the key opens the page");
    press(cx, &o, keys);
    assert!(!list_is_open(cx, &o), "the same key closes it");
    press(cx, &o, keys);
    press(cx, &o, "escape");
    assert!(!list_is_open(cx, &o), "and Esc leaves it as well");
}

#[gpui_kit::test]
fn the_key_over_another_list_puts_the_page_in_its_place(cx: &mut TestAppContext) {
    let o = open(cx, "");
    press(cx, &o, "cmd-p");
    assert!(palette_says(cx, &o).starts_with("palette: everything"), "the one search is open");
    let keys = ROWS.iter().find(|row| row.id == "show-keyboard-shortcuts").expect("the row of the table").binds[0].chords[0];
    press(cx, &o, keys);
    assert!(palette_says(cx, &o).starts_with("palette: keys"), "the page took the place of the list");
}
