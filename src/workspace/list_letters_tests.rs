//! A letter typed with the keyboard on a list that has no field of its own (the Files tree, the Changes list) goes to the next row whose name begins with it, and comes round to the first:
//! the one rule of `files_view::jump_to_letter`, read here as a person types it: on the keyboard of another alphabet, with AltGr, and with a field that has the keyboard, whose
//! letters are its own. The Files tree has had a word of its own since b5201 (`files_view::type_ahead_pick`): the letters of different names within half a second of each other are a prefix, so a pin
//! here that types two different letters has the pause (`pause`) between them that a person's hand has; one letter, said once or again and again, is still `jump_to_letter`.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn temp_folder(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("cursio-list-letters-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    crate::os_fs::canonical(&path).unwrap_or(path)
}

/// A window with one tab whose pane stands in a folder that has the files `names`: the Files tree lists them, or, where `changes` is true, the Changes list holds the three files that
/// the panel tests of the keys use (`src/a.rs`, `src/b.rs`, `src/c.rs`).
pub(super) fn stand(cx: &mut TestAppContext, tag: &str, names: &[&str], changes: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PathBuf) {
    let dir = temp_folder(tag);
    for name in names {
        fs::write(dir.join(name), "text\n").unwrap();
    }
    let root = dir.clone();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |t, _| t.cwd = Some(root.clone()));
        }
        ws.files.following = Some(root.clone());
        if changes {
            super::panel_keys_tests::setup_changes(&mut ws, &root);
        } else {
            ws.files.tree = Some(files::Tree::new(root.clone()));
        }
        ws.focus_current(window, cx);
        ws
    });
    (guard, handle, view, dir)
}

/// A key as a person presses it, and the frames after it.
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().run_until_parked();
}

/// More than half a second between two keys: what is typed after it is a new word (`files_view::type_ahead::TYPE_AHEAD`).
pub(super) fn pause() {
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
}

/// Text as a layout of another alphabet types it, or an input method.
fn type_text(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.input(text, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().run_until_parked();
}

/// A key as Windows says it for AltGr: Ctrl and Alt held together, and the text that the key typed.
fn altgr(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str, typed: &str) {
    cx.update_window(handle, |_, window, cx| {
        let held = gpui_kit::Modifiers { control: true, alt: true, ..gpui_kit::Modifiers::none() };
        window.dispatch_keystroke(gpui_kit::Keystroke { modifiers: held, key: key.to_string(), key_char: Some(typed.to_string()) }, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().run_until_parked();
}

/// The stop of the Tab key that has the keyboard.
pub(super) fn stop(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<String> {
    cx.update_window(handle, |_, window, _| controls::stop_here(window)).expect("the window is open")
}

/// The name of the row of the Files tree that is picked.
pub(super) fn picked_file(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let list = view.read(cx).files.list.as_ref()?.read(cx);
        let id = list.entry(list.selected_index()?)?.item().id.clone();
        Path::new(id.as_ref()).file_name().map(|name| name.to_string_lossy().into_owned())
    })
}

#[gpui_kit::test]
fn a_letter_typed_on_the_files_tree_goes_to_the_next_file_that_begins_with_it_in_any_alphabet_and_with_altgr(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let names = ["apple.txt", "banana.txt", "Blueberry.txt", "cherry.txt", "подарок.txt", "@types.txt"];
    let (_guard, handle, view, dir) = stand(cx, "tree", &names, false);
    press(cx, handle, "cmd-alt-f");
    assert_eq!(stop(cx, handle).as_deref(), Some("files-tree"), "the key puts the keyboard on the files tree");

    press(cx, handle, "c");
    assert_eq!(picked_file(cx, &view).as_deref(), Some("cherry.txt"), "c goes to the file that begins with c");
    pause();
    press(cx, handle, "a");
    assert_eq!(picked_file(cx, &view).as_deref(), Some("apple.txt"), "a goes to the file that begins with a, above the pick");
    // Two begin with b, in whichever order the tree lists them: the letter walks them and comes round (one letter said again is no prefix, `bb` is the next row that begins with b).
    pause();
    press(cx, handle, "b");
    let first = picked_file(cx, &view).expect("a row is picked");
    assert!(first.to_lowercase().starts_with('b'), "b goes to a file that begins with b: {first}");
    press(cx, handle, "b");
    let second = picked_file(cx, &view).expect("a row is picked");
    assert!(second.to_lowercase().starts_with('b') && second != first, "b again goes to the other file that begins with b: {first} then {second}");
    press(cx, handle, "b");
    assert_eq!(picked_file(cx, &view).as_ref(), Some(&first), "and once more, round to the first");
    pause();
    press(cx, handle, "shift-c");
    assert_eq!(picked_file(cx, &view).as_deref(), Some("cherry.txt"), "a capital is the same letter");
    pause();
    press(cx, handle, "z");
    assert_eq!(picked_file(cx, &view).as_deref(), Some("cherry.txt"), "no file begins with z: the pick stays");
    pause();
    type_text(cx, handle, "п");
    assert_eq!(picked_file(cx, &view).as_deref(), Some("подарок.txt"), "a letter of the Russian layout goes to the file that begins with it");
    pause();
    altgr(cx, handle, "q", "@");
    assert_eq!(picked_file(cx, &view).as_deref(), Some("@types.txt"), "what AltGr types is a letter too");
    assert_eq!(stop(cx, handle).as_deref(), Some("files-tree"), "the keyboard stayed on the tree");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_letters_typed_on_the_files_tree_within_half_a_second_are_a_prefix_and_a_pause_ends_the_word(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let names = ["apple.txt", "bluebird.txt", "Blueberry.txt", "blue.txt", "cherry.txt"];
    let (_guard, handle, view, dir) = stand(cx, "prefix", &names, false);
    press(cx, handle, "cmd-alt-f");
    assert_eq!(stop(cx, handle).as_deref(), Some("files-tree"));

    for letter in ["b", "l", "u", "e", "b", "i"] {
        press(cx, handle, letter);
    }
    assert_eq!(picked_file(cx, &view).as_deref(), Some("bluebird.txt"), "bluebi is a prefix of one file");
    pause();
    for letter in ["b", "l", "u", "e", "b", "e", "r"] {
        press(cx, handle, letter);
    }
    assert_eq!(picked_file(cx, &view).as_deref(), Some("Blueberry.txt"), "blueber is the prefix of another, from the pick on and in any case");
    // A prefix that the row that is picked still begins with keeps the pick.
    pause();
    for letter in ["c", "h"] {
        press(cx, handle, letter);
    }
    assert_eq!(picked_file(cx, &view).as_deref(), Some("cherry.txt"));
    press(cx, handle, "e");
    assert_eq!(picked_file(cx, &view).as_deref(), Some("cherry.txt"), "che still begins cherry.txt: the pick stays");
    // After the pause the letter begins a word again: `a` is apple, which comes round from the pick.
    pause();
    press(cx, handle, "a");
    assert_eq!(picked_file(cx, &view).as_deref(), Some("apple.txt"));
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_letter_typed_where_the_files_search_has_the_keyboard_is_its_own_and_the_tree_does_not_jump(cx: &mut TestAppContext) {
    let names = ["apple.txt", "banana.txt", "cherry.txt"];
    let (_guard, handle, view, dir) = stand(cx, "field", &names, false);
    press(cx, handle, "cmd-alt-f");
    let before = picked_file(cx, &view);
    assert!(before.is_some(), "the files tree has a row picked");
    press(cx, handle, "cmd-shift-b");
    assert_ne!(stop(cx, handle).as_deref(), Some("files-tree"), "the key to find a file takes the keyboard from the tree");
    type_text(cx, handle, "c");
    assert_eq!(cx.update(|cx| view.read(cx).files_query(cx)), "c", "the letter went into the field");
    assert_eq!(picked_file(cx, &view), before, "and the tree did not jump to the file that begins with it");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_letter_typed_on_the_changes_list_goes_to_the_next_change_whose_file_begins_with_it_and_not_by_its_folder(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = stand(cx, "changes", &[], true);
    press(cx, handle, "cmd-alt-c");
    assert_eq!(stop(cx, handle).as_deref(), Some("changes-list"), "the key puts the keyboard on the changes list");
    let pick = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).files.card.change_pick);
    assert_eq!(pick(cx), 0);

    press(cx, handle, "c");
    assert_eq!(pick(cx), 2, "c goes to c.rs");
    press(cx, handle, "b");
    assert_eq!(pick(cx), 1, "b goes to b.rs, above the pick");
    press(cx, handle, "a");
    assert_eq!(pick(cx), 0, "a goes to a.rs");
    press(cx, handle, "shift-c");
    assert_eq!(pick(cx), 2, "a capital is the same letter");
    press(cx, handle, "s");
    assert_eq!(pick(cx), 2, "all three are in src, and a file is told by its name and not by its folder: the pick stays");
    press(cx, handle, "z");
    assert_eq!(pick(cx), 2, "no change begins with z: the pick stays");
    assert_eq!(stop(cx, handle).as_deref(), Some("changes-list"), "the keyboard stayed on the list");
    let _ = fs::remove_dir_all(&dir);
}
