//! What the Keyboard page says of sequences, key modes and programs that keys run (k4 of `build184`): the words under the row of a command whose key is a
//! sequence, the sentence under both rows when one key waits for a longer one, and a card for the key modes and one for the programs that the file defines.
//! A page whose file defines none of them has none of this.

use super::keyboard_page::{given, open};
use super::*;
use crate::keymap::table::row_of;

/// A file with a sequence for Zoom pane, a chord of New tab that Split right's sequence goes on from, a key mode and a program that a key runs.
const FILE: &str = r#"
[keys]
zoom-pane = ["cmd-shift-enter", "ctrl-x>ctrl-y>z"]
split-right = "cmd-t>r"
"key-mode:panes" = "ctrl-g"

[[key_mode]]
name = "panes"
[key_mode.keys]
h = "focus-pane-left"
l = "focus-pane-right"

[[key_run]]
name = "Notes"
keys = ["cmd-alt-n"]
run = "~/bin/notes"
cwd = "~/notes"
"#;

/// The words under a command's name on the page, as text.
fn detail(cx: &mut TestAppContext, view: &Entity<SettingsView>, id: &str) -> Option<String> {
    cx.read(|cx| view.read(cx).key_detail(row_of(id).expect("a command of the table")).map(|(words, _)| words.to_string()))
}

#[gpui_kit::test]
fn a_row_with_a_sequence_says_how_it_is_pressed_and_two_rows_that_wait_say_so(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, &given(FILE));
    let said = detail(cx, &view, "zoom-pane").expect("a sequence is told in words");
    assert!(said.starts_with("\u{2303}X \u{2303}Y Z: press the keys one after another"), "{said}");
    let new_tab = detail(cx, &view, "new-tab").expect("New tab waits for the sequence of Split right");
    assert!(new_tab.starts_with("\u{2318}T is also the start of \u{2318}T R (Split right)"), "{new_tab}");
    let split = detail(cx, &view, "split-right").expect("and Split right says what its key starts like");
    assert!(split.contains("starts like the key of New tab"), "{split}");
    assert_eq!(detail(cx, &view, "close-pane"), None, "a command that the file does not touch says nothing");
}

#[gpui_kit::test]
fn the_modes_and_the_programs_of_the_file_are_two_cards_a_search_finds(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &given(FILE));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-modes") && boxes.has("key-mode-row-0"), "the card of the modes is on the page");
    assert!(boxes.has("key-runs") && boxes.has("key-run-row-0"), "and the card of the programs");
    assert!(!boxes.has("key-mode-row-1") && !boxes.has("key-run-row-1"), "one line for each of them");
    let titles: Vec<&str> = cx.read(|cx| view.read(cx).searchable_of(Page::Shortcuts)).into_iter().map(|(title, ..)| title).collect();
    assert!(titles.contains(&"Key modes") && titles.contains(&"Keys that run a program"), "a search finds both: {titles:?}");
}

#[gpui_kit::test]
fn a_file_that_defines_none_has_neither_card_and_says_nothing_of_waits(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("key-modes") && !boxes.has("key-runs"), "a file that defines none has no card");
    assert!(crate::settings_ui::keyboard_page::extra_entries(&Default::default()).is_empty());
    assert!(!said(cx, &view).contains("waits"), "and a file with no sequence says nothing of a key that waits");
}

#[test]
fn a_mode_and_a_program_are_told_in_words() {
    let keys = given(FILE).keys;
    let modes = crate::keymap::modes::Modes::of(&keys);
    let mode = modes.named("panes").expect("the file defines it");
    assert_eq!(crate::settings_ui::keyboard_page::mode_words(mode), "H Focus the pane on the left, L Focus the pane on the right. Esc leaves it");
    let scripts = crate::keymap::scripts::Scripts::of(&keys);
    let script = scripts.iter().next().expect("the file has a program");
    let said = crate::settings_ui::keyboard_page::script_words(script);
    assert!(said.starts_with("Runs ~/bin/notes in the background (in the folder "), "{said}");
}

#[gpui_kit::test]
fn a_script_that_reads_the_page_is_told_which_key_waits_for_which(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, &given(FILE));
    let told = said(cx, &view);
    assert!(told.contains("  keys: new-tab waits at \u{2318}T for split-right\n"), "{told}");
}
