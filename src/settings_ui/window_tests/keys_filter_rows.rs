//! Settings, Keyboard: the row `Filter`, first under `In the window`: a box that narrows the commands below it to those that have the words typed in their name, the name of their
//! group, their id or their keys, and an empty box is the whole list, as the page always was. Nothing is written. What is typed is read back from the items the page is drawn from;
//! Escape in the box empties it before it does anything else.

use super::super::keyboard_page::narrowed;
use super::keyboard_page::{hit, touch};
use super::*;
use crate::keymap::table::{Group, ROWS, row_of};
use std::cell::Cell;
use std::collections::HashSet;

fn kept_with(keys: &config::KeysConfig, typed: &str) -> HashSet<&'static str> {
    narrowed(typed, keys).expect("something was typed")
}

fn kept(typed: &str) -> HashSet<&'static str> {
    kept_with(&Config::default().keys, typed)
}

#[test]
fn nothing_typed_is_the_whole_list_and_only_spaces_is_nothing() {
    let keys = Config::default().keys;
    assert_eq!(narrowed("", &keys), None);
    assert_eq!(narrowed("   ", &keys), None, "spaces are no words");
}

#[test]
fn the_name_of_a_command_keeps_it_and_not_the_commands_that_have_none_of_its_words() {
    let (paste, quit) = (row_of("paste").expect("the table has paste"), row_of("quit").expect("the table has quit"));
    let some = kept(paste.title());
    assert!(some.contains(paste.id), "{some:?}");
    assert!(!some.contains(quit.id), "a command that has none of the words is not kept: {some:?}");
    assert!(some.len() < ROWS.len(), "fewer than all {} are kept: {some:?}", ROWS.len());
    // Every word that was typed has to be in the command, as the search of the settings has it: a word that no command has keeps none.
    assert!(kept("zzqxj").is_empty());
    assert!(kept(&format!("{} zzqxj", paste.title())).is_empty());
}

#[test]
fn the_name_of_a_group_keeps_the_commands_of_the_group() {
    let some = kept(Group::Find.words());
    for row in ROWS.iter().filter(|row| row.group == Group::Find) {
        assert!(some.contains(row.id), "{} is of the group the words name: {some:?}", row.id);
    }
}

#[test]
fn the_keys_a_command_has_now_are_found_and_not_the_keys_it_had() {
    let mut keys = Config::default().keys;
    assert!(!kept_with(&keys, "j").contains("paste"), "paste has no key with a J in it, nor a word that begins with one");
    keys.rows.insert("paste".to_string(), vec!["ctrl-alt-shift-j".to_string()]);
    assert!(kept_with(&keys, "j").contains("paste"), "the key it has now is found");
}

fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.items(Page::Shortcuts, window, cx).iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect())
    })
    .expect("the window is open")
}

/// The heads that the page has, and whether it has a line of words of its own after a head or a card (what it says when no command stays).
fn heads_and_line(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> (Vec<&'static str>, bool) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Shortcuts, window, cx);
            let heads = items.iter().filter_map(|item| if let Item::Heading(word) = item { Some(*word) } else { None }).collect();
            (heads, items.iter().any(|item| matches!(item, Item::About(_))))
        })
    })
    .expect("the window is open")
}

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_keys_filter(text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn typed(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).keys_filter.read(cx).text().to_string())
}

#[gpui_kit::test]
fn a_word_narrows_the_commands_to_those_that_have_it_and_nothing_typed_brings_them_all_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let (paste, quit) = (row_of("paste").expect("paste").title(), row_of("quit").expect("quit").title());
    let all = titles(cx, handle, &view);
    assert!(all.contains(&paste) && all.contains(&quit), "the whole list has both: {all:?}");
    type_in(cx, handle, &view, paste);
    let some = titles(cx, handle, &view);
    assert!(some.contains(&paste), "{some:?}");
    assert!(!some.contains(&quit), "a command that has none of the words is not listed: {some:?}");
    assert!(some.len() < all.len(), "{} of {}", some.len(), all.len());
    type_in(cx, handle, &view, "");
    assert_eq!(titles(cx, handle, &view), all, "an empty box is the whole list again");
}

#[gpui_kit::test]
fn a_group_none_of_whose_commands_stay_has_no_head_and_a_filter_that_keeps_nothing_says_so_and_stays_in_sight(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let (heads, line) = heads_and_line(cx, handle, &view);
    assert!(Group::ALL.iter().all(|group| heads.contains(&group.words())), "every group has its head to begin with: {heads:?}");
    assert!(!line, "and no line of words of its own: nothing is narrowed");
    type_in(cx, handle, &view, row_of("paste").expect("paste").title());
    let (heads, line) = heads_and_line(cx, handle, &view);
    let paste_group = row_of("paste").expect("paste").group;
    assert!(heads.contains(&paste_group.words()), "the group of a command that stays keeps its head: {heads:?}");
    assert!(Group::ALL.iter().any(|group| !heads.contains(&group.words())), "a group none of whose commands stay has none: {heads:?}");
    assert!(!line, "a command stays, so there is nothing to say");
    type_in(cx, handle, &view, "zzqxj");
    let (heads, line) = heads_and_line(cx, handle, &view);
    assert!(Group::ALL.iter().all(|group| !heads.contains(&group.words())), "no command stays, so no head of a group does: {heads:?}");
    assert!(line, "the list says that none stays");
    touch(cx, handle, &view, "keys-filter");
}

#[gpui_kit::test]
fn escape_in_the_box_empties_it_first_and_then_closes_the_settings_as_it_does_anywhere(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let all = titles(cx, handle, &view);
    let closed = Rc::new(Cell::new(0));
    let heard = closed.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::Close) {
                heard.set(heard.get() + 1);
            }
        })
    });
    type_in(cx, handle, &view, row_of("paste").expect("paste").title());
    touch(cx, handle, &view, "keys-filter");
    hit(cx, handle, "escape");
    assert_eq!(typed(cx, &view), "", "the first Escape empties the box");
    assert_eq!(closed.get(), 0, "and the settings stay");
    assert_eq!(titles(cx, handle, &view), all, "the whole list is back");
    hit(cx, handle, "escape");
    assert_eq!(closed.get(), 1, "the second Escape is the settings' own: it asks them to close");
}
