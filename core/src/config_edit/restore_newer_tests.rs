//! The fourth pass of `night_restore_old_state`, for the writer of `config.toml`: a file of a newer build (or a file with a slip of a hand in it) has, in one key, a word that this build has no choice
//! for. The reader leaves that key out and says so (`Config::parse_keeping_the_good_keys`), the window works, and the person goes on changing the settings in it: each change is written, and what the
//! file says of the key that was left out stays as it was.

use super::*;
use crate::config::Language;

/// A file as a newer build writes it: `language` says a word that this build has no choice for, then a key and a table of its own, and the person's comments.
const NEWER: &str = "# my settings\nlanguage = \"klingon\" # a word of a newer build\nzzz_key_of_a_newer_build = 3\n\n[terminal]\nscrollback = 5000 # mine\nzzz_flag = true\n\n[zzz_table_of_a_newer_build]\nsome = \"thing\"\n";

/// A file with a slip of a hand: a word where a number is.
const SLIP: &str = "[terminal]\nscrollback = \"many\" # to be put right\ncopy_on_select = true\n";

fn left_out(text: &str) -> Vec<String> {
    let (_, left) = Config::parse_keeping_the_good_keys(text).expect("a file with a word that is left out is read");
    left.into_iter().map(|one| one.key).collect()
}

#[test]
fn a_setting_is_changed_in_a_file_that_has_a_word_of_a_newer_build_and_the_word_stays_where_it_is() {
    assert_eq!(left_out(NEWER), ["language"], "the file is one that is read with a key left out");
    let change = Change::Set { table: "terminal", key: "scrollback", value: Setting::Int(6000) };
    let after = apply(NEWER, &[change]).unwrap_or_else(|why| panic!("a change of one setting is not made for a word that the file had before it: {why}"));
    assert_eq!(after, NEWER.replace("scrollback = 5000 # mine", "scrollback = 6000 # mine"), "the number is the only thing that changed");
    let (changed, left) = Config::parse_keeping_the_good_keys(&after).unwrap();
    assert_eq!((changed.terminal.scrollback, left.len()), (6000, 1));
}

#[test]
fn a_setting_is_changed_in_a_file_that_has_a_slip_of_a_hand_and_the_slip_stays_for_its_owner_to_put_right() {
    assert_eq!(left_out(SLIP), ["terminal.scrollback"]);
    let change = Change::Set { table: "terminal", key: "copy_on_select", value: Setting::Bool(false) };
    let after = apply(SLIP, &[change]).unwrap_or_else(|why| panic!("a change of one setting is not made for a slip that the file had before it: {why}"));
    assert_eq!(after, SLIP.replace("copy_on_select = true", "copy_on_select = false"));
    assert_eq!(left_out(&after), ["terminal.scrollback"]);
}

#[test]
fn a_change_that_would_leave_another_key_out_is_not_made_where_the_file_has_a_key_left_out_already() {
    let change = Change::Set { table: "rail", key: "show", value: Setting::Text("sometimes".into()) };
    let error = apply(NEWER, &[change]).unwrap_err();
    assert!(error.contains("can read"), "{error}");
}

#[test]
fn a_key_that_was_left_out_is_not_set_to_another_word_that_is_left_out_too() {
    // What checks the word of a change (`setting set` asks no more of it) still holds where the file has that key wrong already: a word that is no choice is not written.
    let change = Change::Set { table: "", key: "language", value: Setting::Text("sindarin".into()) };
    let error = apply(NEWER, &[change]).unwrap_err();
    assert!(error.contains("can read"), "{error}");
}

#[test]
fn the_key_that_was_left_out_is_set_to_a_word_that_it_takes_and_is_read_again() {
    let after = apply(NEWER, &[Change::Set { table: "", key: "language", value: Setting::Text("ru".into()) }]).unwrap_or_else(|why| panic!("{why}"));
    let (config, left) = Config::parse_keeping_the_good_keys(&after).unwrap();
    assert_eq!((config.language, left.len()), (Language::Ru, 0));
    assert!(after.contains("zzz_key_of_a_newer_build = 3") && after.contains("[zzz_table_of_a_newer_build]"), "{after}");
}
