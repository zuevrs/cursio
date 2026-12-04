//! What is said of the keys that a person's file gives, in the language of the window (`i18n_other_b`, his A1033): a line about a command that a file names is one sentence with the id put in as the
//! file wrote it (an id is no word of a language), and a line that names the commands that two keys belong to says each of them in its own words. With Russian forced the tests read the real
//! `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};

/// A file of keys: the commands and the words each one is given.
fn file_of(rows: &[(&str, &[&str])]) -> KeysConfig {
    let mut keys = KeysConfig::default();
    for (id, words) in rows {
        keys.rows.insert((*id).to_string(), words.iter().map(|word| (*word).to_string()).collect());
    }
    keys
}

#[test]
fn a_line_about_a_command_that_is_none_is_one_sentence_with_the_id_put_in_as_the_file_wrote_it() {
    assert_eq!(i18n::lang(), Lang::En);
    let mine = file_of(&[("zzz-not-a-command", &["cmd-x"])]);
    assert_eq!(problems(&mine), ["keys.zzz-not-a-command is not a command: it is left out"]);

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // The sentence is the row of the table, and the id stays what the file says in it: a person searches the file for it.
    assert_eq!(problems(&mine), ["keys.zzz-not-a-command — не команда, строка пропущена"]);
}

#[test]
fn a_line_that_names_the_two_commands_of_one_key_says_each_of_them_in_the_words_of_the_window() {
    // New tab is given the key of Reopen closed tab.
    let mine = file_of(&[("new-tab", &["cmd-shift-t"])]);
    let clash = |lines: Vec<String>, marker: &str| lines.into_iter().find(|line| line.contains(marker)).expect("the two commands that have one key are told");
    let english = clash(problems(&mine), "both have");
    assert!(english.starts_with("New tab and Reopen closed tab both have "), "{english}");
    assert!(english.ends_with(": only one of them runs"), "{english}");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // Mended to the new fact: the sentence has its row now, so the Russian line is found by the command that it names and not by the English `both have`.
    let russian = clash(problems(&mine), "Вернуть закрытую вкладку");
    assert!(russian.contains("Вернуть закрытую вкладку"), "the command that the table has words for is said in them: {russian}");
    assert!(!russian.contains("Reopen closed tab"), "{russian}");
    // The key is drawn as it was, and no line is lost or doubled by the words.
    let key = english.trim_start_matches("New tab and Reopen closed tab both have ").trim_end_matches(": only one of them runs").to_string();
    assert!(russian.contains(&key), "{russian}");
    assert_eq!(problems(&mine).len(), 1, "one line for the one clash");
}
