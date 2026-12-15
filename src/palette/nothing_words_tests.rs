//! What the one search says when it has nothing to list: a read that is not done is not the same as nothing matching, and a project with no file says so.

use super::*;

fn one_with(files: &[&str], no_files: &str, reading: &str) -> One {
    let files = Arc::new(files.iter().map(|path| path.to_string()).collect());
    One { sources: Sources { files, no_files: no_files.to_string(), reading: reading.to_string(), ..Sources::default() }, recent: Vec::new() }
}

#[test]
fn the_files_of_a_project_with_none_are_said_to_be_none_and_not_a_blank_line() {
    let one = one_with(&[], "", "");
    for rest in ["", "main"] {
        let (said, hint) = nothing_in_one(&one, Narrow::Files, rest);
        assert!(!said.trim().is_empty(), "{rest:?} has a line that says something");
        assert!(hint.is_none(), "{rest:?}: a hint to type part of a name is no help where there are no names");
    }
}

#[test]
fn the_reason_that_a_list_of_files_has_is_said_when_there_is_one() {
    let one = one_with(&[], "this is why", "");
    for rest in ["", "main"] {
        assert_eq!(nothing_in_one(&one, Narrow::Files, rest).0, "this is why", "{rest:?}");
    }
    // With files in the list the line is about what was typed, and is not the one of a project that has none.
    let listed = one_with(&["src/main.rs"], "", "");
    let empty = one_with(&[], "", "");
    assert_ne!(nothing_in_one(&listed, Narrow::Files, "zzz").0, nothing_in_one(&empty, Narrow::Files, "zzz").0);
    assert!(nothing_in_one(&listed, Narrow::Files, "").1.is_some());
}

#[test]
fn words_that_find_nothing_while_a_read_is_not_done_say_what_is_read_and_not_that_nothing_matches() {
    let reading = "a read is going on";
    let one = one_with(&[], reading, reading);
    let done = one_with(&["src/main.rs"], "", "");
    let nothing = nothing_in_one(&done, Narrow::All, "zzz").0;
    assert_ne!(nothing, reading, "no read is going on: nothing matches is what is true");
    assert_eq!(nothing_in_one(&one, Narrow::All, "main").0, reading);
    // Nothing typed was looked for, and a narrowed list says what it has always said of its own.
    assert_eq!(nothing_in_one(&one, Narrow::All, "").0, nothing);
    assert_eq!(nothing_in_one(&one, Narrow::Files, "main").0, reading);
}

/// The count of the files of a project is made from a list that stops at `disk::INDEXED`: a list that is as long as it gets is at least that many, as every cut count says, and the noun is the many form then.
#[test]
fn the_count_of_the_files_of_a_project_is_a_least_where_its_list_is_as_long_as_it_gets_in_each_language() {
    let said = |count: usize| nothing_in_one(&one_with(&vec!["a.rs"; count], "", ""), Narrow::Files, "").0;
    let most = crate::disk::INDEXED;
    assert_eq!(said(1), "1 file in this project");
    assert_eq!(said(2), "2 files in this project");
    assert_eq!(said(most - 1), "99,999 files in this project");
    assert_eq!(said(most), "100,000+ files in this project");
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    assert_eq!(said(21), "Файлов в этом проекте: 21");
    assert_eq!(said(most), "Файлов в этом проекте: 100\u{a0}000+");
}
