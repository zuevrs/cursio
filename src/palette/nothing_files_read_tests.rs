//! What the one search says of words that nothing in the list of files goes with, when that list is not the whole of the project: the rest is on its way, or it did not come. Neither is the same as
//! nothing matching, and neither is the same as a project with no file. The sentences are the test's own, so that what is asked is which of them is said.

use super::*;

fn one_with(files: &[&str], files_read: FilesRead, said: &str) -> One {
    let files = Arc::new(files.iter().map(|path| path.to_string()).collect());
    let reading = if files_read.is_whole() { String::new() } else { said.to_string() };
    let sources = Sources { files, root: Some(PathBuf::from("/work/api")), files_read, no_files: said.to_string(), reading, ..Sources::default() };
    One { sources, recent: Vec::new() }
}

#[test]
fn a_word_that_no_known_file_goes_with_is_the_read_while_the_list_is_not_whole_with_files_in_it_or_without() {
    let reading = "the files are read";
    let whole = one_with(&["src/early.rs"], FilesRead::Whole, "");
    let nothing = nothing_in_one(&whole, Narrow::Files, "later").0;
    assert_ne!(nothing, reading, "a list that was all read says what is true of it");
    for known in [&["src/early.rs"][..], &[]] {
        let one = one_with(known, FilesRead::Reading, reading);
        for narrow in [Narrow::Files, Narrow::All] {
            assert_eq!(nothing_in_one(&one, narrow, "later").0, reading, "{narrow:?} with {} known", known.len());
        }
    }
}

#[test]
fn a_list_that_is_read_says_that_a_name_may_be_typed_and_a_word_that_is_typed_says_no_more() {
    let reading = "the files are read";
    let one = one_with(&["src/early.rs"], FilesRead::Reading, reading);
    let (said, hint) = nothing_in_one(&one, Narrow::Files, "");
    assert_eq!(said, reading);
    assert!(hint.is_some(), "with nothing typed there is something to try among the names that are known");
    assert!(nothing_in_one(&one, Narrow::Files, "later").1.is_none(), "with a word typed the line is the one that says the files are read");
}

#[test]
fn a_list_that_did_not_come_says_so_and_why_and_is_not_a_project_with_no_file() {
    let failed = "the files did not load";
    let none = one_with(&[], FilesRead::Whole, "");
    for known in [&["src/early.rs"][..], &[]] {
        let one = one_with(known, FilesRead::Failed("no route to the computer\nsecond line".to_string()), failed);
        for (narrow, rest) in [(Narrow::Files, ""), (Narrow::Files, "later"), (Narrow::All, "later")] {
            let (said, why) = nothing_in_one(&one, narrow, rest);
            assert_eq!(said, failed, "{narrow:?} {rest:?} with {} known", known.len());
            assert_ne!(said, nothing_in_one(&none, Narrow::Files, rest).0, "a project that has no file is another thing");
            assert_eq!(why.as_deref(), Some("no route to the computer"), "{narrow:?} {rest:?}: why is the line under, and is one line");
        }
    }
}

#[test]
fn a_read_of_something_else_says_its_own_and_the_files_that_were_read_say_nothing_of_it() {
    // The Threads are read while the files are whole: the line is the Threads', and says nothing under it.
    let mut one = one_with(&["src/early.rs"], FilesRead::Whole, "");
    one.sources.reading = "the Threads are read".to_string();
    assert_eq!(nothing_in_one(&one, Narrow::All, "later"), ("the Threads are read".to_string(), None));
}
