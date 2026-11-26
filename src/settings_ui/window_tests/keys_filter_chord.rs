//! Settings, Keyboard: a key typed into the row `Filter` (`cmd+k`, `⇧⌘P`) lists every command that shows it on the page, and a sequence that begins with it; a key that no command has is read as
//! words, as anything else typed there is. What is typed is read back from the items the page is drawn from, as `keys_filter_rows` does.

use super::super::keyboard_page::narrowed;
use super::*;
use crate::keymap::table::row_of;
use std::collections::HashSet;

fn kept_with(keys: &config::KeysConfig, typed: &str) -> HashSet<&'static str> {
    narrowed(typed, keys).expect("something was typed")
}

fn kept(typed: &str) -> HashSet<&'static str> {
    kept_with(&Config::default().keys, typed)
}

#[test]
fn a_key_typed_lists_the_commands_that_show_it_and_not_the_others() {
    let some = kept("cmd+k");
    assert!(some.contains("clear-screen"), "the Terminal's Clear screen has the key: {some:?}");
    assert!(!some.contains("command-palette"), "the palette's ⌘K is the key of a Thread and of the palette itself, which its row does not show: {some:?}");
    assert!(!some.contains("paste") && !some.contains("quit"), "a command that has other keys is not listed: {some:?}");
    assert!(some.len() < crate::keymap::table::ROWS.len() / 4, "a few commands and not the page: {}", some.len());
    let both = kept("cmd+l");
    assert!(both.contains("quote-selection") && both.contains("add-to-prompt"), "two commands that have the same key, each in a context of its own, are both listed: {both:?}");
}

#[test]
fn every_way_to_type_the_key_lists_the_same_commands() {
    let command_k = kept("cmd+k");
    for text in ["Cmd+K", "cmd-k", "cmd k", "⌘K", "command+k", "  cmd + k "] {
        assert_eq!(kept(text), command_k, "{text:?}");
    }
    assert_eq!(kept("⇧⌘P"), kept("shift+cmd+p"));
    assert!(kept("cmd+shift+p").contains("command-palette"), "the palette has two keys and either one lists it");
    assert!(kept("cmd+p").contains("command-palette"));
}

#[test]
fn the_key_a_command_has_now_lists_it_and_the_key_it_had_does_not() {
    let mut keys = Config::default().keys;
    assert!(kept_with(&keys, "cmd+v").contains("paste"), "its key as Cursio gives it");
    keys.rows.insert("paste".to_string(), vec!["ctrl-alt-shift-j".to_string()]);
    assert!(kept_with(&keys, "ctrl+alt+shift+j").contains("paste"), "the key it has now");
    assert!(!kept_with(&keys, "cmd+v").contains("paste"), "and not the key it had");
}

#[test]
fn every_command_that_was_given_the_key_is_listed_with_it() {
    let mut keys = Config::default().keys;
    for id in ["paste", "quit", "zoom-pane"] {
        keys.rows.insert(id.to_string(), vec!["ctrl-alt-shift-j".to_string()]);
    }
    let some = kept_with(&keys, "ctrl+alt+shift+j");
    assert_eq!(some, HashSet::from(["paste", "quit", "zoom-pane"]), "the three that were given it, and no other");
}

#[test]
fn a_sequence_is_listed_under_the_key_that_begins_it_and_not_under_the_one_that_ends_it() {
    let mut keys = Config::default().keys;
    keys.rows.insert("zoom-pane".to_string(), vec!["cmd-k>cmd-s".to_string()]);
    assert!(kept_with(&keys, "cmd+k").contains("zoom-pane"), "its first key is what the window waits on");
    assert!(!kept_with(&keys, "cmd+s").contains("zoom-pane"), "its second key is bound to nothing by itself");
}

#[test]
fn the_prefix_is_listed_under_its_own_key_and_not_while_there_is_none() {
    let mut keys = Config::default().keys;
    assert!(!kept_with(&keys, "ctrl+b").contains("prefix"), "no prefix is set");
    keys.prefix = Some("ctrl-b".to_string());
    assert!(kept_with(&keys, "ctrl+b").contains("prefix"));
    assert!(!kept_with(&keys, "ctrl+a").contains("prefix"), "another key is not the prefix");
}

#[test]
fn a_key_no_command_has_is_read_as_words_and_a_word_that_looks_like_no_key_stays_one() {
    assert!(kept("cmd+alt+shift+j").is_empty(), "nothing has it, and no word of the page is in it");
    let paste = row_of("paste").expect("the table has paste");
    assert!(kept(paste.title()).contains(paste.id), "a name is still a name");
    assert!(kept("tab").contains("new-tab"), "a key with no modifier is a word, as it always was: `tab` is in the name of New tab");
}

fn listed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> (HashSet<&'static str>, Option<&'static str>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Shortcuts, window, cx);
            let titles = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
            let line = items.iter().find_map(|item| if let Item::About(line) = item { Some(*line) } else { None });
            (titles, line)
        })
    })
    .expect("the window is open")
}

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_keys_filter(text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn a_key_typed_into_the_box_lists_its_commands_and_a_key_none_has_says_so_in_words_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let (clear, palette, paste) = (row_of("clear-screen").expect("row").title(), row_of("command-palette").expect("row").title(), row_of("paste").expect("row").title());
    let (all, line) = listed(cx, handle, &view);
    assert!(all.contains(clear) && all.contains(palette) && all.contains(paste) && line.is_none());
    type_in(cx, handle, &view, "cmd+k");
    let (some, line) = listed(cx, handle, &view);
    assert!(some.contains(clear), "the command that has the key is listed: {some:?}");
    assert!(!some.contains(paste) && !some.contains(palette), "and the others are not: {some:?}");
    assert!(line.is_none(), "a command stays, so there is nothing to say");
    type_in(cx, handle, &view, "cmd+alt+shift+j");
    let (none, key_line) = listed(cx, handle, &view);
    assert!(!none.contains(clear) && !none.contains(palette) && !none.contains(paste), "no command has it: {none:?}");
    let key_line = key_line.expect("the page says that none stays");
    type_in(cx, handle, &view, "zzqxj");
    let (_, word_line) = listed(cx, handle, &view);
    assert_ne!(word_line.expect("the page says that none stays"), key_line, "a key that nothing has is told as a key, and words that nothing has as words");
    type_in(cx, handle, &view, "");
    assert_eq!(listed(cx, handle, &view).0, all, "an empty box is the whole list again");
}
