//! What the editor of the config file says when a key that should hold a list does not, in the language of the window: what was being added (a program, a
//! folder, an agent) is told by a whole sentence of the table for each, and not by a piece of a sentence put into another. With Russian forced the test reads
//! the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};

/// What `list` says of a key that holds a number and no list, for what was being added to it.
fn refused(what: Listed) -> String {
    let mut doc: DocumentMut = "tools = 3\n".parse().expect("a document of one key");
    list(&mut doc, "tools", what, true).expect_err("a number is no list")
}

#[test]
fn what_was_being_added_is_told_by_a_whole_sentence_for_each_and_the_key_is_put_in() {
    assert_eq!(refused(Listed::Program), "`tools` is not a list, so a program cannot be added to it");
    assert_eq!(refused(Listed::Folder), "`tools` is not a list, so a folder cannot be added to it");
    assert_eq!(refused(Listed::Agent), "`tools` is not a list, so an agent cannot be added to it");

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!(refused(Listed::Program), "`tools` — не список, поэтому в него нельзя добавить программу");
    assert_eq!(refused(Listed::Folder), "`tools` — не список, поэтому в него нельзя добавить папку");
    assert_eq!(refused(Listed::Agent), "`tools` — не список, поэтому в него нельзя добавить агента");
}
