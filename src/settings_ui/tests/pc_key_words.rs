//! The words of the Keyboard page and of the row `New tab opens` that name keys, as a Mac says them and as a PC does (`x4` of build202): a Mac says its glyphs byte for byte as
//! before, and a PC the words on its caps, and never the Windows key, which the system keeps for itself.

use super::*;
use keyboard_page::{recording_words, taps_tip_as};
use new_tab_row::other_key_as;

#[test]
fn a_recording_tells_a_mac_its_four_glyphs_as_it_always_did_and_a_pc_the_words_of_the_three_keys_it_can_hold() {
    // MENDED to the new fact: the keys that can be tapped twice are told by the tip of the box that waits for keys (`taps_tip_as`) and no longer by a clause of the line under the row,
    // which says what ends the recording. The wording is not pinned: only which keys the tip names for each system, and that Backspace is told where a key can be taken away.
    let glyphs = "\u{2318}, \u{2325}, \u{2303} or \u{21e7}";
    let (mac, pc) = (taps_tip_as(false), taps_tip_as(true));
    assert!(mac.contains(glyphs), "{mac}");
    assert!(pc.contains("Alt, Ctrl or Shift") && !pc.contains('\u{2318}'), "{pc}");
    let (plain, over) = (recording_words(false), recording_words(true));
    assert!(!plain.contains("Backspace") && over.contains("Backspace"), "{plain} / {over}");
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
