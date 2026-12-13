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
    let one = one_with(&[], "The files did not load", "");
    for rest in ["", "main"] {
        assert_eq!(nothing_in_one(&one, Narrow::Files, rest).0, "The files did not load", "{rest:?}");
    }
    // With files in the list the line is about what was typed, as it was.
    let one = one_with(&["src/main.rs"], "", "");
    assert_eq!(nothing_in_one(&one, Narrow::Files, "zzz").0, "Nothing matches");
    assert!(nothing_in_one(&one, Narrow::Files, "").1.is_some());
}

#[test]
fn words_that_find_nothing_while_a_read_is_not_done_say_what_is_read_and_not_that_nothing_matches() {
    let one = one_with(&[], "Reading the files of this project\u{2026}", "Reading the files of this project\u{2026}");
    assert_eq!(nothing_in_one(&one, Narrow::All, "main").0, "Reading the files of this project\u{2026}");
    // Nothing typed was looked for, and a narrowed list says what it has always said of its own.
    assert_eq!(nothing_in_one(&one, Narrow::All, "").0, "Nothing matches");
    assert_eq!(nothing_in_one(&one, Narrow::Files, "main").0, "Reading the files of this project\u{2026}");
    // No read going on: nothing matches is what is true.
    let done = one_with(&["src/main.rs"], "", "");
    assert_eq!(nothing_in_one(&done, Narrow::All, "zzz").0, "Nothing matches");
}
