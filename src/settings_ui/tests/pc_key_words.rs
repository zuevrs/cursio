//! The words of the Keyboard page and of the row `New tab opens` that name keys, as a Mac says them and as a PC does (`x4` of build202): a Mac says its glyphs byte for byte as
//! before, and a PC the words on its caps, and never the Windows key, which the system keeps for itself.

use super::*;
use keyboard_page::recording_words_as;
use new_tab_row::other_key_as;

#[test]
fn a_recording_tells_a_mac_its_four_glyphs_as_it_always_did_and_a_pc_the_words_of_the_three_keys_it_can_hold() {
    assert_eq!(recording_words_as(false, false), "Press the keys you want, or tap \u{2318}, \u{2325}, \u{2303} or \u{21e7} twice. Esc leaves it as it is");
    assert_eq!(
        recording_words_as(false, true),
        "Press the keys you want, or tap \u{2318}, \u{2325}, \u{2303} or \u{21e7} twice. Esc leaves it as it is, Backspace takes this key away"
    );
    assert_eq!(recording_words_as(true, false), "Press the keys you want, or tap Alt, Ctrl or Shift twice. Esc leaves it as it is");
    assert_eq!(recording_words_as(true, true), "Press the keys you want, or tap Alt, Ctrl or Shift twice. Esc leaves it as it is, Backspace takes this key away");
}

#[test]
fn the_row_of_a_new_tab_names_the_key_of_the_other_kind_as_a_mac_always_did_and_a_pc_by_the_key_it_binds() {
    use config::NewTabOpens::{Terminal, Thread};
    assert_eq!(other_key_as(false, Thread), "\u{2325}\u{2318}T opens a Terminal");
    assert_eq!(other_key_as(false, Terminal), "\u{2325}\u{2318}N opens a Thread");
    assert_eq!(other_key_as(true, Thread), "Alt+Shift+N opens a Terminal");
    assert_eq!(other_key_as(true, Terminal), "Ctrl+Shift+N opens a Thread");
}

#[test]
fn the_sentence_of_the_projects_page_names_the_key_that_opens_a_project_in_the_words_of_the_system() {
    use crate::keymap::live::keys_or_as;
    assert_eq!(keys_or_as(false, "go-to-project", "\u{2318}O"), Some("\u{2318}O"));
    assert_eq!(keys_or_as(true, "go-to-project", "\u{2318}O"), Some("Ctrl+Shift+O"));
    assert_eq!(keys_or_as(true, "a-command-the-table-does-not-have", "\u{2318}O"), None, "a PC says no key for a command that has none there");
}
