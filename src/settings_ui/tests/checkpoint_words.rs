//! The Checkpoints row of the Agents page says what Undo gets and what it costs, in the words of a person who only wants to know
//! whether Undo is safe and whether it skips a big project (P3-9 of the third audit), and not how git keeps a checkpoint or which key of
//! the config file sets a limit: those are the config file's own comments.

use super::*;

#[test]
fn the_row_says_what_undo_gets_and_where_it_stops_in_files_and_megabytes_and_nothing_of_how_git_keeps_it() {
    let said = checkpoints_page::checkpoints_about("50,000 files", "2,048 MiB");
    // Mended to the NEW fact: the row of the limits went into the row of the switch, so the one sentence carries the two limits that a person can use (how many files, how much in all). The pin of
    // the words `disk space in big projects` and of `a file over 50 MiB is left out` is deleted: they are pins of words of the window, and the single-file limit stays a key of the file.
    assert!(said.contains("50,000 files") && said.contains("2,048 MiB"), "{said}");
    for git_word in ["git", "refs", "objects", "checkpoints_max", "config file"] {
        assert!(!said.contains(git_word), "{said:?} says {git_word:?}");
    }
    // The row and the search's list of rows are one function: the numbers are the ones in force.
    let (files, size, _) = crate::chat_checkpoint::limit_words(&crate::checkpoint::Limits::from_config(&Config::default()));
    assert!(checkpoints_page::checkpoints_about(&files, &size).contains(&files));
}
