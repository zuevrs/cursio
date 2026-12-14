//! A key put on a command where the command is (`remap.rs`, b2510): what the file keeps, what it kept (the way back), and the cases that change nothing. No window: the other command that
//! a press runs is what `edit::taken_by` found, and is given here.

use super::chord::Chord;
use super::remap::{self, Lines, Outcome};
use super::table::row_of;
use crate::config::KeysConfig;
use crate::testkit::small::{strings as words};

fn keys(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, words)| (id.to_string(), words.iter().map(|word| word.to_string()).collect())).collect(), ..KeysConfig::default() }
}

fn chord(text: &str) -> Chord {
    Chord::parse(text).unwrap_or_else(|| panic!("{text} is not a chord"))
}

/// What a file that is written `lines` says, after the lines are put into it: a line with words sets that command, none takes its line out.
fn written(mut file: KeysConfig, lines: &Lines) -> KeysConfig {
    for (id, said) in lines {
        match said {
            Some(said) => {
                file.rows.insert(id.to_string(), said.clone());
            }
            None => {
                file.rows.remove(*id);
            }
        }
    }
    file
}

fn remapped(outcome: Outcome) -> remap::Remapped {
    match outcome {
        Outcome::Remapped(done) => done,
        other => panic!("the key was put on the command: {other:?}"),
    }
}

/// `remap::put` for a key that no other command has.
fn alone(row: &'static super::table::Row, keys: &KeysConfig, at: Option<usize>, chord: Chord) -> Outcome {
    remap::put(row, keys, at, chord, &[], &|_| false)
}

#[test]
fn a_key_put_over_the_first_key_is_what_the_file_keeps_and_the_way_back_is_what_it_kept() {
    let row = row_of("new-tab").expect("the row of New tab");
    let file = KeysConfig::default();
    let done = remapped(alone(row, &file, Some(0), chord("ctrl-t")));
    assert_eq!(done.now, vec![("new-tab", Some(words(&["ctrl-t"])))], "the key takes the place of the first one");
    assert_eq!(done.before, vec![("new-tab", None)], "the file had no line for it: the way back takes the line out");
    let after = written(file.clone(), &done.now);
    assert_ne!(after, file, "the key is in the file now");
    assert_eq!(written(after, &done.before), file, "and the way back leaves the file as it was");
}

#[test]
fn a_key_that_is_added_stands_beside_the_keys_the_command_has() {
    let row = row_of("new-tab").expect("the row of New tab");
    let done = remapped(alone(row, &KeysConfig::default(), None, chord("alt-cmd-j")));
    let kept = done.now[0].1.clone().expect("the command has words in the file now");
    assert!(kept.len() >= 2 && kept.contains(&"alt-cmd-j".to_string()), "the table's key is still there beside it: {kept:?}");
}

#[test]
fn the_way_back_of_a_command_that_had_a_line_is_that_line() {
    let row = row_of("new-tab").expect("the row of New tab");
    let file = keys(&[("new-tab", &["cmd-shift-x"])]);
    let done = remapped(alone(row, &file, Some(0), chord("ctrl-t")));
    assert_eq!(done.before, vec![("new-tab", Some(words(&["cmd-shift-x"])))], "what the file had is what is written back");
    assert_eq!(written(written(file.clone(), &done.now), &done.before), file);
}

#[test]
fn a_command_that_gets_the_tables_own_key_back_is_put_back_whole_and_its_line_goes() {
    let row = row_of("new-tab").expect("the row of New tab");
    let file = keys(&[("new-tab", &["cmd-shift-x"])]);
    let own = Chord::parse(row.default_chords()[0]).expect("the table's key is a chord");
    let done = remapped(alone(row, &file, Some(0), own));
    assert_eq!(done.now, vec![("new-tab", None)], "the table's own keys are not written");
    assert_eq!(done.before, vec![("new-tab", Some(words(&["cmd-shift-x"])))]);
}

#[test]
fn the_key_the_command_has_already_changes_nothing() {
    let row = row_of("new-tab").expect("the row of New tab");
    let own = Chord::parse(row.default_chords()[0]).expect("the table's key is a chord");
    assert_eq!(alone(row, &KeysConfig::default(), Some(0), own), Outcome::Same);
    // One that it has in another place of its list is the same.
    let two = keys(&[("new-tab", &["cmd-t", "alt-cmd-j"])]);
    assert_eq!(alone(row, &two, Some(0), chord("alt-cmd-j")), Outcome::Same);
}

// Mended to the new fact: a key that another command has is taken from it (`remap_take_tests`), and what is kept from the command that has it is one that the page does not change.
#[test]
fn a_key_that_a_command_that_cannot_be_changed_has_is_not_taken_from_it() {
    let (row, other) = (row_of("new-tab").expect("New tab"), row_of("quote-selection").expect("Quote the selection"));
    assert!(!other.rebindable, "the page does not change this row");
    assert_eq!(remap::put(row, &KeysConfig::default(), Some(0), chord("ctrl-t"), &[other], &|_| true), Outcome::Taken(other), "nothing is written, and the other command is named");
}

#[test]
fn the_words_name_the_command_and_the_key_and_the_same_words_come_from_every_way_in() {
    let row = row_of("new-tab").expect("the row of New tab");
    let done = remapped(alone(row, &KeysConfig::default(), Some(0), chord("ctrl-t")));
    let key = super::edit::Token::Chord(chord("ctrl-t")).glyphs();
    assert!(done.words.contains(row.title()) && done.words.contains(&key), "{:?} says {:?} and {key:?}", done.words, row.title());
    assert_eq!(done.words, remap::words(row, &super::edit::Token::Chord(chord("ctrl-t"))), "the Keyboard page says it with the same function");
}

#[test]
fn before_is_what_the_file_says_of_each_command_named() {
    let file = keys(&[("new-tab", &["cmd-shift-x"])]);
    let said = remap::before(&file, &[("new-tab", None), ("split-right", None)]);
    assert_eq!(said, vec![("new-tab", Some(words(&["cmd-shift-x"]))), ("split-right", None)]);
}
