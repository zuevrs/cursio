//! What the Keyboard page says of the keys that run several commands (b3659): a card for the entries of the file with their keys, a search that finds it, none of it
//! for a file that has none, and the words that say what an entry does. The entries are written in the file (`[[key_commands]]`); the page only says them.

use super::keyboard_page::{given, open};
use super::*;

/// A file with an entry of two commands and two keys, and an entry that has a command that is none.
const FILE: &str = r#"
[[key_commands]]
name = "A pane on the right"
keys = ["alt-cmd-r", "ctrl-cmd-y"]
commands = ["split-right", "focus-pane-right"]

[[key_commands]]
keys = ["alt-cmd-j"]
commands = ["next-tab", "no-such-command"]
"#;

#[gpui_kit::test]
fn the_entries_of_the_file_are_a_card_with_one_line_each_that_a_search_finds(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &given(FILE));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-commands") && boxes.has("key-commands-row-0") && boxes.has("key-commands-row-1"), "the card of the entries is on the page");
    assert!(!boxes.has("key-commands-row-2"), "one line for each of them");
    let titles: Vec<&str> = cx.read(|cx| view.read(cx).searchable_of(Page::Shortcuts)).into_iter().map(|(title, ..)| title).collect();
    assert!(titles.contains(&"Keys that run several commands"), "a search finds it: {titles:?}");
}

#[gpui_kit::test]
fn a_file_that_has_none_has_no_card_and_a_search_finds_nothing_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("key-commands"), "a file that has none has no card");
    let titles: Vec<&str> = cx.read(|cx| view.read(cx).searchable_of(Page::Shortcuts)).into_iter().map(|(title, ..)| title).collect();
    assert!(!titles.contains(&"Keys that run several commands"), "{titles:?}");
}

#[test]
fn an_entry_is_told_by_the_commands_that_run_and_the_one_that_is_none_is_not_among_them() {
    let keys = given(FILE).keys;
    let entries = crate::keymap::run_commands::Entries::of(&keys);
    let first = entries.get(0).expect("the first entry");
    assert_eq!(first.name, "A pane on the right");
    let said = first.says();
    let (split, focus) = ("Split right", "Focus the pane on the right");
    assert!(said.find(split).zip(said.find(focus)).is_some_and(|(a, b)| a < b), "{said}");
    let second = entries.get(1).expect("the second entry still has a command that works");
    assert!(second.says().contains("Next tab") && !second.says().contains("no-such-command"), "{}", second.says());
}
