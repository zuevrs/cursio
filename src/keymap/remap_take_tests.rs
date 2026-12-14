//! A key put on a command that another command has (`remap::put` with the holders of the key): the other command gives it up, both lines are written together, the way back writes both,
//! and the words name who had it. A command that cannot be changed keeps its key, and so does one that the press does not run, as before. No window: the holders are what `edit::holders`
//! found, and which of their keys the press runs is given here.

use super::chord::Chord;
use super::edit::{self, Token};
use super::remap::{self, Lines, Outcome};
use super::table::{Row, row_of};
use crate::config::KeysConfig;

fn chord(text: &str) -> Chord {
    Chord::parse(text).unwrap_or_else(|| panic!("{text} is not a chord"))
}

fn row(id: &str) -> &'static Row {
    row_of(id).unwrap_or_else(|| panic!("{id} is no row of the table"))
}

/// What a file that is written `lines` says, after the lines are put into it.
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

/// The keys of a command of a file, as the page lists them.
fn keys_of(id: &str, file: &KeysConfig) -> Vec<Token> {
    edit::tokens_of(row(id), file)
}

/// The press that is the key `text`: what a holder's key must be to be the one that the press runs.
fn runs_on(text: &str) -> impl Fn(&Token) -> bool {
    let key = edit::same_token(&Token::Chord(chord(text)));
    move |held| edit::same_token(held) == key
}

fn remapped(outcome: Outcome) -> remap::Remapped {
    match outcome {
        Outcome::Remapped(done) => done,
        other => panic!("the key was put on the command: {other:?}"),
    }
}

#[test]
fn a_key_that_another_command_has_is_taken_from_it_and_both_lines_are_written_and_both_come_back() {
    let (next, new) = (row("next-tab"), row("new-tab"));
    let file = KeysConfig::default();
    let own = new.default_chords()[0];
    let done = remapped(remap::put(next, &file, Some(0), chord(own), &[new], &runs_on(own)));
    let ids: Vec<&str> = done.now.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, ["new-tab", "next-tab"], "the command that gives the key up is written with the one that takes it");
    let after = written(file.clone(), &done.now);
    assert!(keys_of("new-tab", &after).is_empty(), "New tab has no key left: it had the one");
    assert_eq!(keys_of("next-tab", &after).first(), Some(&Token::Chord(chord(own))), "and Next tab has it in the place of its first");
    assert_eq!(done.before, vec![("new-tab", None), ("next-tab", None)], "the files had no lines for either: the way back takes both out");
    assert_eq!(written(after, &done.before), file, "the way back gives both commands what they had");
}

#[test]
fn the_other_command_keeps_the_keys_that_the_press_does_not_run() {
    let (next, palette) = (row("next-tab"), row("command-palette"));
    let file = KeysConfig::default();
    let two = palette.default_chords();
    assert!(two.len() >= 2, "the palette has two keys in the table: {two:?}");
    let done = remapped(remap::put(next, &file, Some(0), chord(two[1]), &[palette], &runs_on(two[1])));
    let after = written(file, &done.now);
    let kept: Vec<Token> = keys_of("command-palette", &after);
    assert!(kept.contains(&Token::Chord(chord(two[0]))) && !kept.contains(&Token::Chord(chord(two[1]))), "it keeps its first key and loses the second: {kept:?}");
}

#[test]
fn a_command_that_cannot_be_changed_keeps_its_key_and_is_named() {
    let (next, fixed) = (row("next-tab"), row("quote-selection"));
    assert!(!fixed.rebindable, "the row is one that the page does not change");
    let own = fixed.default_chords()[0];
    assert_eq!(remap::put(next, &KeysConfig::default(), Some(0), chord(own), &[fixed], &runs_on(own)), Outcome::Taken(fixed), "nothing is written, and the command is named");
}

#[test]
fn a_holder_that_the_press_takes_nothing_from_is_named_and_nothing_is_written() {
    let (next, new) = (row("next-tab"), row("new-tab"));
    let own = new.default_chords()[0];
    assert_eq!(remap::put(next, &KeysConfig::default(), Some(0), chord(own), &[new], &|_| false), Outcome::Taken(new), "the key would stay with both");
}

#[test]
fn every_command_that_has_the_key_gives_it_up_and_the_words_name_them_all() {
    let (next, new, other) = (row("next-tab"), row("new-tab"), row("previous-tab"));
    let own = new.default_chords()[0];
    // A file that gave Previous tab the same key as New tab has, and another key beside it.
    let file = KeysConfig { rows: [("previous-tab".to_string(), vec![own.to_string(), "alt-cmd-j".to_string()])].into_iter().collect(), ..KeysConfig::default() };
    let done = remapped(remap::put(next, &file, Some(0), chord(own), &[new, other], &runs_on(own)));
    let ids: Vec<&str> = done.now.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, ["new-tab", "previous-tab", "next-tab"]);
    for each in [next, new, other] {
        assert!(done.words.contains(each.title()), "{:?} names {:?}", done.words, each.title());
    }
    let after = written(file, &done.now);
    assert_eq!(keys_of("previous-tab", &after), [Token::Chord(chord("alt-cmd-j"))], "Previous tab keeps the key that the press does not run");
}

#[test]
fn the_words_name_the_command_that_took_the_key_the_key_and_the_one_it_was_taken_from() {
    let (next, new) = (row("next-tab"), row("new-tab"));
    let own = new.default_chords()[0];
    let done = remapped(remap::put(next, &KeysConfig::default(), Some(0), chord(own), &[new], &runs_on(own)));
    let key = Token::Chord(chord(own)).glyphs();
    assert!(done.words.contains(next.title()) && done.words.contains(&key) && done.words.contains(new.title()), "{:?} says {:?}, {key:?} and {:?}", done.words, next.title(), new.title());
    assert_eq!(done.words, remap::words_taking(next, &Token::Chord(chord(own)), &[new]), "the Keyboard page says it with the same function");
    assert_ne!(done.words, remap::words(next, &Token::Chord(chord(own))), "and it is not the words of a key that was free");
}
