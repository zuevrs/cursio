//! The keys that wait for a longer one, and the words that the Keyboard page says of a sequence (`edit::waits`, `wait_words`, `sequence_words`; k4 of
//! `build184`): which pairs of keys wait, what each row says, and that a file with no sequence in it has none, so that the page of a person who wrote
//! none says nothing new.

use super::edit::{self, path_glyphs};
use super::table::{ROWS, Row, row_of};
use crate::config::KeysConfig;

fn keys(prefix: Option<&str>, rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig {
        prefix: prefix.map(str::to_string),
        rows: rows.iter().map(|(id, list)| (id.to_string(), list.iter().map(|word| word.to_string()).collect())).collect(),
        ..KeysConfig::default()
    }
}

fn row(id: &str) -> &'static Row {
    row_of(id).unwrap_or_else(|| panic!("{id} is a command"))
}

/// The pairs of a file, as the ids of the command that waits and the command whose sequence it waits for.
fn pairs(file: &KeysConfig) -> Vec<(&'static str, &'static str)> {
    edit::waits(file).iter().map(|wait| (wait.short.id, wait.long.id)).collect()
}

#[test]
fn a_chord_that_starts_a_sequence_of_another_command_waits_for_it_and_both_rows_say_so() {
    // New tab keeps `cmd-t`, and Split right has `cmd-t>r`: pressing ⌘T waits for the R, and runs New tab when it does not come.
    let file = keys(None, &[("split-right", &["cmd-t>r"])]);
    let all = edit::waits(&file);
    assert_eq!(pairs(&file), [("new-tab", "split-right")]);
    assert_eq!(path_glyphs(&all[0].short_path), "\u{2318}T");
    assert_eq!(path_glyphs(&all[0].long_path), "\u{2318}T R");
    let short = edit::wait_words(row("new-tab"), &file).expect("New tab says that it waits");
    assert!(short.starts_with("\u{2318}T is also the start of \u{2318}T R (Split right): "), "{short}");
    let long = edit::wait_words(row("split-right"), &file).expect("and so does Split right");
    assert!(long.starts_with("\u{2318}T R starts like the key of New tab"), "{long}");
    assert_eq!(edit::wait_words(row("close-pane"), &file), None, "a command that has nothing to do with it says nothing");
    // The file is not told off for it: it is allowed, and only said under the rows.
    assert_eq!(edit::problems(&file), Vec::<String>::new());
}

#[test]
fn a_shorter_sequence_waits_for_a_longer_one_that_goes_on_from_it() {
    // Mended to the new fact (b3565): Control-G alone is Go to line's key in the viewer of a file and would wait for these as well, so they begin on Control-O.
    let file = keys(None, &[("close-pane", &["ctrl-o>x"]), ("zoom-pane", &["ctrl-o>x>z"])]);
    assert_eq!(pairs(&file), [("close-pane", "zoom-pane")]);
}

#[test]
fn two_sequences_that_only_begin_alike_wait_for_nothing() {
    let file = keys(None, &[("split-right", &["ctrl-a>r"]), ("split-down", &["ctrl-a>d"])]);
    assert_eq!(pairs(&file), Vec::<(&str, &str)>::new());
    for id in ["split-right", "split-down"] {
        assert_eq!(edit::wait_words(row(id), &file), None, "{id}");
    }
}

#[test]
fn a_key_after_the_prefix_waits_for_a_sequence_that_goes_on_from_it_as_the_wait_sees_them() {
    // `prefix c` is New tab's key where a prefix is set, and `ctrl-b>c>d` is a sequence that goes on from the same two chords.
    let file = keys(Some("ctrl-b"), &[("split-right", &["ctrl-b>c>d"])]);
    let all = edit::waits(&file);
    assert_eq!(pairs(&file), [("new-tab", "split-right")], "{all:?}");
    assert_eq!(path_glyphs(&all[0].short_path), "\u{2303}B C");
}

#[test]
fn several_waits_of_one_row_are_one_sentence_and_a_count() {
    // ⌘T starts two sequences, so New tab waits for both.
    let file = keys(None, &[("split-right", &["cmd-t>r"]), ("split-down", &["cmd-t>d"])]);
    let found = pairs(&file);
    assert!(found.len() == 2 && found.contains(&("new-tab", "split-right")) && found.contains(&("new-tab", "split-down")), "{found:?}");
    let said = edit::wait_words(row("new-tab"), &file).expect("New tab waits");
    assert!(said.ends_with(". 1 more like it"), "{said}");
}

#[test]
fn a_row_with_a_sequence_says_how_it_is_pressed_and_a_row_with_none_says_nothing() {
    let file = keys(None, &[("zoom-pane", &["cmd-k>cmd-s>z", "cmd-shift-enter"])]);
    let said = edit::sequence_words(row("zoom-pane"), &file).expect("a sequence is told in words");
    assert_eq!(said, "\u{2318}K \u{2318}S Z: press the keys one after another, with no more than a second and a half between them");
    assert_eq!(edit::sequence_words(row("new-tab"), &file), None);
}

#[test]
fn a_file_that_says_nothing_has_no_wait_and_no_sequence_to_tell() {
    let nothing = KeysConfig::default();
    assert!(edit::waits(&nothing).is_empty());
    assert!(ROWS.iter().all(|row| edit::wait_words(row, &nothing).is_none() && edit::sequence_words(row, &nothing).is_none()));
}
