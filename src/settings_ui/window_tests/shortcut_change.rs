//! The quiet strip of the Keyboard page about default keys that an update changed (`shortcut_change.rs`, his A1404): while changes wait for an answer the page opens with ONE strip that counts them,
//! lists each with the key it had and the key it has side by side and marks a new key that another command the person set already has, with `Keep previous` and `Use new`; the two buttons answer
//! as the line at the foot of the window does (the old keys go to the file through the setting event, or none), and the strip then says what was done, with Undo, which puts the keys and the
//! record back. A page with nothing waiting, and a trial window, have no strip. A test says that a control is drawn and never how it looks.

use super::keyboard_page::touch;
use super::*;
use crate::config_edit::{self, Pick};
use crate::keymap::moved::Keyboard;
use crate::keymap::shipped::{self, Record};

/// The version whose table the old record is of.
const BEFORE: &str = "0.1.0-alpha.1";

/// A window's thread leaves nothing held for the next test.
struct Forget;

impl Drop for Forget {
    fn drop(&mut self) {
        shipped::hold(None);
    }
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| (*word).to_string()).collect()
}

/// The record that the start before left: today's table, with the keys that two commands had in the version before.
fn older() -> Record {
    let mut record = Record::of_today(BEFORE, Keyboard::Mac);
    record.keys.insert("close-tab".to_string(), words(&["cmd-shift-w"]));
    record.keys.insert("next-tab".to_string(), words(&["ctrl-tab", "cmd-shift-]"]));
    record
}

/// The Keyboard page after a start that found `older()`, with `config` as the person's file; `trial` is a window that keeps its data apart.
fn page(cx: &mut TestAppContext, name: &str, config: &Config, trial: bool) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let path = crate::testkit::scratch::fresh(&format!("shortcut-change-page-{name}")).join("shipped_keys.json");
    shipped::keep_at(path.clone());
    older().save(&path);
    shipped::learn_as(&path, env!("CARGO_PKG_VERSION"), Keyboard::Mac, &config.keys, trial);
    settings_window(cx, Page::Shortcuts, config)
}

/// The strip about shortcuts, where it stands among the banners of the page (the first of all, unless the file has a fault in its keys, which a banner of its own says above it): its name, its
/// title, and how many rows and buttons it has.
fn strip_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Option<(usize, &'static str, String, usize, usize)> {
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Shortcuts, window, cx))).expect("the window is open");
    items.into_iter().enumerate().find_map(|(at, item)| match item {
        Item::Banner(banner) if banner.name.starts_with("shortcut-") => Some((at, banner.name, banner.title.to_string(), banner.rows.len(), banner.actions.len())),
        _ => None,
    })
}

/// The strip's name and how many rows and buttons it has, when the page has a strip about shortcuts.
fn strip(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Option<(&'static str, usize, usize)> {
    strip_of(cx, handle, view).map(|(_, name, _, rows, buttons)| (name, rows, buttons))
}

/// What the shell does with a pick of keys: the file is written and the settings window is shown the file as it is now.
fn follow(cx: &mut TestAppContext, view: &Entity<SettingsView>, config: &Config, pick: &Pick) -> Config {
    let text = config_edit::apply("", &pick.changes()).expect("the picks are written");
    let mut next = config.clone();
    next.keys = Config::parse(&text).expect("and read again").keys;
    cx.update(|cx| view.update(cx, |view, cx| view.show(&next, ThemeChoice::Auto, cx)));
    next
}

#[gpui_kit::test]
fn while_changes_wait_the_page_opens_with_one_strip_that_lists_each_with_its_old_and_new_key_and_has_both_answers(cx: &mut TestAppContext) {
    let _forget = Forget;
    let (_guard, handle, view) = page(cx, "list", &Config::default(), false);
    let (at, name, title, rows, buttons) = strip_of(cx, handle, &view).expect("the page has the strip");
    assert_eq!((at, name, rows, buttons), (0, "shortcut-change", 2, 2), "it opens the page: two commands changed, and there are two answers");
    assert!(title.contains('2'), "the title counts the changes: {title:?}");
    let boxes = drawn(cx, handle);
    for name in ["settings-banner-shortcut-change", "keys-shortcut-keep", "keys-shortcut-use", "shortcut-change-row-close-tab", "shortcut-change-row-next-tab"] {
        assert!(boxes.has(name), "{name} is on the page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("shortcut")).collect::<Vec<_>>());
    }
    assert!(!boxes.has("keys-shortcut-undo"), "nothing was answered, so nothing is taken back");
    assert!(!boxes.0.keys().any(|name| name.starts_with("shortcut-change-shared-")), "no key is shared with a command that the person set");
}

#[gpui_kit::test]
fn a_new_key_that_a_command_the_person_set_already_has_is_marked_in_its_row_and_only_there(cx: &mut TestAppContext) {
    let _forget = Forget;
    let config = Config::parse("[keys]\nreopen-closed-tab = \"alt-cmd-w\"\n").unwrap();
    let (_guard, handle, view) = page(cx, "shared", &config, false);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("shortcut-change-shared-close-tab-reopen-closed-tab"), "{:?}", boxes.0.keys().filter(|name| name.contains("shortcut")).collect::<Vec<_>>());
    assert!(!boxes.0.keys().any(|name| name.starts_with("shortcut-change-shared-next-tab")), "the other row has nothing shared");
    let (at, _, _, rows, _) = strip_of(cx, handle, &view).expect("the strip");
    assert_eq!(rows, 2, "both are still in the list");
    assert!(at > 0, "and it stands under the banner that says the two keys clash, which is a fault of the file's own and comes first");
}

#[gpui_kit::test]
fn keep_previous_on_the_page_picks_the_old_keys_and_the_strip_says_so_with_undo_which_puts_them_back(cx: &mut TestAppContext) {
    let _forget = Forget;
    let config = Config::default();
    let (_guard, handle, view) = page(cx, "keep", &config, false);
    let (picked, _picking) = listen(cx, &view);
    touch(cx, handle, &view, "keys-shortcut-keep");
    let picks = picked.borrow().clone();
    let [Pick::Keys(lines)] = picks.as_slice() else { panic!("one write of keys: {picks:?}") };
    let close = lines.iter().find(|(id, _)| *id == "close-tab").and_then(|(_, keys)| keys.clone()).expect("the command that moved has keys of its own now");
    assert_eq!(close.first().map(String::as_str), Some("cmd-shift-w"), "its old key first");

    // The file says it now, as the shell tells the window; the strip is the one that says what was done.
    let kept = follow(cx, &view, &config, &picks[0]);
    assert_eq!(strip(cx, handle, &view), Some(("shortcut-answered", 0, 1)));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("keys-shortcut-undo") && !boxes.has("keys-shortcut-keep") && !boxes.has("keys-shortcut-use"), "Undo and nothing to answer");

    touch(cx, handle, &view, "keys-shortcut-undo");
    let picks = picked.borrow().clone();
    assert_eq!(picks.len(), 2, "Undo writes the keys back: {picks:?}");
    let Pick::Keys(back) = &picks[1] else { panic!("keys: {picks:?}") };
    assert!(back.iter().any(|(id, keys)| *id == "close-tab" && keys.is_none()), "the command goes back to its table's keys: {back:?}");
    follow(cx, &view, &kept, &picks[1]);
    assert_eq!(strip(cx, handle, &view), Some(("shortcut-change", 2, 2)), "and the two changes wait again, as a quiet line");
}

#[gpui_kit::test]
fn use_new_on_the_page_writes_no_key_and_undo_asks_again(cx: &mut TestAppContext) {
    let _forget = Forget;
    let (_guard, handle, view) = page(cx, "use", &Config::default(), false);
    let (picked, _picking) = listen(cx, &view);
    touch(cx, handle, &view, "keys-shortcut-use");
    assert!(picked.borrow().is_empty(), "`Use new` writes no key: {:?}", picked.borrow());
    assert_eq!(strip(cx, handle, &view), Some(("shortcut-answered", 0, 1)));
    touch(cx, handle, &view, "keys-shortcut-undo");
    assert!(picked.borrow().is_empty(), "nothing was written, so nothing is put back");
    assert_eq!(strip(cx, handle, &view), Some(("shortcut-change", 2, 2)));
}

#[gpui_kit::test]
fn a_page_with_nothing_waiting_and_a_trial_window_have_no_strip(cx: &mut TestAppContext) {
    let _forget = Forget;
    // The person set a key for both commands that changed: theirs, so nothing waits.
    let mine = Config::parse("[keys]\nclose-tab = \"cmd-w\"\nnext-tab = \"ctrl-n\"\n").unwrap();
    let (guard, handle, view) = page(cx, "set", &mine, false);
    assert_eq!(strip(cx, handle, &view), None, "a key the person set is not in the list");
    assert!(!drawn(cx, handle).0.keys().any(|name| name.contains("shortcut-change") || name.contains("keys-shortcut")));
    drop(guard);
    // A trial window keeps its data apart and asks nothing, whatever the keys.
    let (_guard, handle, view) = page(cx, "trial", &Config::default(), true);
    assert_eq!(strip(cx, handle, &view), None, "a trial window has no strip");
}
