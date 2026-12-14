//! The laws of the keys that need no window: what a place says of a command's keys is what the table binds (also after a person changed them), every row of the table is drawn on the
//! Keyboard page, and every chord of the table is met on the Cyrillic layouts of the study as it is on the Russian one. The same laws over the keymap itself are in `app/key_laws_tests.rs`.

use super::chord::Chord;
use super::cyrillic_fixtures_tests::four;
use super::layout::{Fires, Layout};
use super::layout_fixtures_tests::nine;
use super::live::{hint, keys_or, remember, tab_keys, tip_keys};
use super::table::{self, Group};
use crate::config::KeysConfig;

/// Puts the keys of the thread's window back to the ones that Cursio gives when a test ends, also when it fails.
struct Reset;

impl Drop for Reset {
    fn drop(&mut self) {
        remember(&KeysConfig::default());
    }
}

/// A file that gives these commands these keys.
fn given(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, words)| (id.to_string(), words.iter().map(|word| word.to_string()).collect())).collect(), ..KeysConfig::default() }
}

#[test]
fn a_place_that_wrote_its_keys_by_hand_says_the_keys_that_a_person_gave_the_command() {
    let _reset = Reset;
    // The keys that Cursio gives are said as the place always said them.
    assert_eq!(keys_or("new-tab", "\u{2318}T"), Some("\u{2318}T"));
    assert_eq!(tip_keys("new-tab", "\u{2318}T").as_deref(), Some("\u{2318}T"));
    // A person gave the command another key: the tooltip says it, as the palette does.
    remember(&given(&[("new-tab", &["alt-cmd-j"])]));
    assert_eq!(keys_or("new-tab", "\u{2318}T"), Some("\u{2325}\u{2318}J"));
    assert_eq!(tip_keys("new-tab", "\u{2318}T").as_deref(), Some("\u{2325}\u{2318}J"));
    assert_eq!(hint("new-tab"), keys_or("new-tab", "\u{2318}T"));
    // Another command keeps the words of its place.
    assert_eq!(keys_or("split-right", "\u{2318}D"), Some("\u{2318}D"));
    // A command that was given no key says none, where the place's words were a key.
    remember(&given(&[("new-tab", &[])]));
    assert_eq!(keys_or("new-tab", "\u{2318}T"), None);
    // The keys put back: the place's words again.
    remember(&KeysConfig::default());
    assert_eq!(keys_or("new-tab", "\u{2318}T"), Some("\u{2318}T"));
}

#[test]
fn the_keys_of_go_to_tab_follow_what_a_person_gave_it_and_say_the_default_before() {
    let _reset = Reset;
    assert_eq!(tab_keys(3).as_deref(), Some("\u{2318}3"));
    remember(&given(&[("tab-3", &["ctrl-3"])]));
    assert_eq!(tab_keys(3).as_deref(), Some("\u{2303}3"));
    assert_eq!(tab_keys(4).as_deref(), Some("\u{2318}4"), "the other tabs are as they were");
    remember(&KeysConfig::default());
    assert_eq!(tab_keys(3).as_deref(), Some("\u{2318}3"));
}

#[test]
fn every_row_of_the_table_is_in_a_group_that_the_keyboard_page_draws() {
    for row in table::all() {
        assert!(Group::ALL.contains(&row.group), "{}: its group has no heading on the page, so the page would not list it", row.id);
    }
}

/// Every chord that a command of the table has before a person says otherwise, in each context it works in, each once.
fn chords_of_the_table() -> Vec<Chord> {
    let mut found: Vec<Chord> = Vec::new();
    for row in table::all() {
        for bind in row.binds {
            for chord in bind.chords.iter().filter_map(|word| Chord::parse(word)) {
                if !found.contains(&chord) {
                    found.push(chord);
                }
            }
        }
    }
    found
}

fn russian() -> Layout {
    nine().into_iter().find(|(name, _)| *name == "Russian").expect("the Russian layout is one of the nine").1
}

#[test]
fn each_of_the_four_cyrillic_layouts_reads_its_chords_from_the_command_row_as_the_russian_one_does() {
    assert!(russian().commands_read_latin());
    for (who, layout) in four() {
        assert!(layout.commands_read_latin(), "{who}: a Cyrillic letter on the key of a and a Latin one under Command");
    }
}

#[test]
fn every_chord_of_the_table_is_met_on_each_of_the_four_as_it_is_on_the_russian_layout() {
    let chords = chords_of_the_table();
    let russian = russian();
    for (who, layout) in four() {
        for chord in &chords {
            let fires = layout.fires(chord);
            assert_ne!(fires, Fires::No, "{who}: no key makes {}", chord.unparse());
            assert_eq!(fires, russian.fires(chord), "{who}: {} is met as on the Russian layout", chord.unparse());
        }
    }
}
