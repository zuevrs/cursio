//! A control is pressed by its name, and the name is made of its words (`probe::slug`): in a window that speaks Russian the words are in other letters, so the name is made of the English that
//! they were asked for with, and a script has one name for the control in every language. A text that no row of the table tells (a file's name, a person's own words) is a name as it stands.

use super::*;
use crate::i18n::{self, Lang, Row};
use std::collections::HashMap;

/// The table of Russian, as the window reads it.
const RU: &str = include_str!("../../i18n/ru.tsv");

/// Texts of the window that stand alone in the table, each told by a Russian text that no other English text is told by (a text that two are told by cannot be given back).
const WORDS: [&str; 4] = ["Waiting for the agent", "Starting", "Not sent", "Reading"];

fn name(text: &str) -> String {
    slug(text, || "none".to_string())
}

#[test]
fn a_name_is_made_of_the_english_of_the_words_in_a_window_that_speaks_russian_as_in_one_that_speaks_english() {
    let in_english: Vec<String> = WORDS.iter().map(|words| name(words)).collect();
    assert_eq!(in_english, ["waiting-for-the-agent", "starting", "not-sent", "reading"], "an English window names a control by its words");
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (&words, expected) in WORDS.iter().zip(&in_english) {
        let shown = i18n::text(words);
        assert_ne!(shown, words, "{words} has a Russian row: the window draws other letters than the name is made of");
        assert_eq!(&name(shown), expected, "the name of {words} in a Russian window");
    }
}

#[test]
fn a_text_that_the_table_does_not_tell_is_a_name_as_it_stands_in_a_russian_window_and_has_none_where_it_has_no_letters_of_ours() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(name("src/main.rs"), "src-main-rs", "a path is no word of the table");
    assert_eq!(name("Release 2"), "release-2");
    assert_eq!(name("Привет, мир"), "none", "words that no row tells and that have no Latin letters have no name of their own");
}

/// The rows that give one English text one Russian text, as `(English, Russian)`, and how many rows (of words and of counted nouns) each Russian text stands in.
fn the_table() -> (Vec<(String, String)>, HashMap<String, usize>) {
    let (mut rows, mut told_by) = (Vec::new(), HashMap::new());
    for (_, row) in i18n::rows(RU) {
        match row {
            Row::Words { key, words } => {
                let words = i18n::unescape(words);
                *told_by.entry(words.clone()).or_default() += 1;
                rows.push((i18n::unescape(key), words));
            }
            Row::Counted { forms, .. } => {
                for form in forms {
                    *told_by.entry(i18n::unescape(form)).or_default() += 1;
                }
            }
            Row::Bad => {}
        }
    }
    (rows, told_by)
}

#[test]
fn every_text_of_the_table_that_only_one_english_text_is_told_by_is_given_back_as_the_name_that_the_english_makes() {
    let (rows, told_by) = the_table();
    // The names of the English texts first: an English text that is also some Russian text of the table is not asked in an English window as it is in a Russian one.
    let english: Vec<String> = rows.iter().map(|(key, _)| name(key)).collect();
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let mut broken = Vec::new();
    for ((key, words), english) in rows.iter().zip(&english) {
        if english == "none" || key == words || told_by[words.as_str()] != 1 {
            continue;
        }
        let russian = name(words);
        if &russian != english {
            broken.push(format!("{key:?} is named {english:?} in English and {russian:?} in Russian"));
        }
    }
    assert!(broken.is_empty(), "{} of {} rows:\n{}", broken.len(), rows.len(), broken.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn a_name_does_not_change_when_a_word_of_the_window_changes_its_spelling() {
    assert_eq!(name("Diff colors"), "diff-colours");
    assert_eq!(name("Tab behavior"), "tab-behaviour");
    assert_eq!(name("Color"), "colour");
    assert_eq!(name("Color-blind"), "colour-blind");
    assert_eq!(name("Color schemes"), "color-schemes", "a text that the file has no line for is named by its own words");
}
