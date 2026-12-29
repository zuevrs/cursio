//! The three keys that work from any program (Show Cursio, Answer agents, Quick Entry) at the start (b1929): a Mac has them, and a PC has none until the one switch of the
//! Shortcuts page puts them back (`config_edit::Pick::PcKeys`). `Ctrl+Alt` is what a keyboard with an AltGr key sends for the letter that key types, so a key of this kind that
//! the program took by itself would take a letter from a person who never asked for a shortcut.

use super::*;
use crate::config_edit::{self, Pick};

/// What the three are in a config: whether Show Cursio is on, and the keys of Answer agents and Quick Entry (empty is none).
fn the_three(config: &Config) -> (bool, &str, &str) {
    (config.hotkey.enabled, config.rail.key.as_str(), config.quick_entry.key.as_str())
}

#[test]
fn a_pc_has_none_of_the_three_keys_at_the_start_and_every_other_system_has_them() {
    let at_start = if cfg!(windows) { (false, "", "") } else { (true, "ctrl-alt-i", "ctrl-alt-q") };
    assert_eq!(the_three(&Config::default()), at_start);
    // A file that says nothing of them is the same: nothing comes of the file's own words.
    assert_eq!(the_three(&Config::parse("").unwrap()), at_start);
    // The key of Show Cursio is there to be switched on, as it always was: a PC is not without the key it would have.
    assert_eq!(Config::default().hotkey.key, "ctrl-alt-c");
}

#[test]
fn a_file_that_names_the_keys_or_turns_them_off_is_what_it_says_on_every_system() {
    let named = Config::parse("[hotkey]\nenabled = true\nkey = \"ctrl-alt-j\"\n[rail]\nkey = \"ctrl-alt-k\"\n[quick_entry]\nkey = \"ctrl-alt-l\"\n").unwrap();
    assert_eq!(the_three(&named), (true, "ctrl-alt-k", "ctrl-alt-l"));
    assert_eq!(named.hotkey.key, "ctrl-alt-j");
    let off = Config::parse("[hotkey]\nenabled = false\n[rail]\nkey = \"\"\n[quick_entry]\nkey = \"\"\n").unwrap();
    assert_eq!(the_three(&off), (false, "", ""));
}

#[test]
fn the_switch_of_the_page_sets_the_three_keys_and_takes_them_away_and_leaves_the_key_a_person_chose_for_show_cursio() {
    let on = config_edit::apply("", &Pick::PcKeys(true).changes()).unwrap();
    let config = Config::parse(&on).unwrap();
    assert_eq!(the_three(&config), (true, ANSWER_KEY, QUICK_KEY), "{on}");
    assert_eq!(config.hotkey.key, SHOW_KEY, "{on}");
    let off = config_edit::apply(&on, &Pick::PcKeys(false).changes()).unwrap();
    assert_eq!(the_three(&Config::parse(&off).unwrap()), (false, "", ""), "{off}");
    // The key that a person chose for Show Cursio is theirs: the switch turns that shortcut on and off, and does not write its key.
    let own = config_edit::apply("[hotkey]\nenabled = false\nkey = \"ctrl-alt-j\"\n", &Pick::PcKeys(true).changes()).unwrap();
    let config = Config::parse(&own).unwrap();
    assert_eq!((config.hotkey.enabled, config.hotkey.key.as_str()), (true, "ctrl-alt-j"), "{own}");
    // And the three are the keys that every other system has from the start, which is what `a_pc_has_none...` reads: one set of names.
    assert_eq!((SHOW_KEY, ANSWER_KEY, QUICK_KEY), ("ctrl-alt-c", "ctrl-alt-i", "ctrl-alt-q"));
}
