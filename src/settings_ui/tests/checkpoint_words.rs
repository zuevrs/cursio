//! The Checkpoints rows of the Agents page say what Undo gets and what it costs, in the words of a person who only wants to know
//! whether Undo is safe and whether it takes disk space (P3-9 of the third audit), and not how git keeps a checkpoint or which key of
//! the config file sets a limit: those are the config file's own comments.

use super::*;

#[test]
fn the_switch_says_what_undo_gets_and_what_it_costs_and_nothing_of_how_git_keeps_it() {
    let about = checkpoints_page::CHECKPOINTS_ABOUT;
    assert!(about.starts_with("Undo can take back a whole turn.") && about.contains("disk space in big projects"), "{about}");
    for git_word in ["git", "refs", "objects", "checkpoints_max"] {
        assert!(!about.contains(git_word), "{about:?} says {git_word:?}");
    }
}

#[test]
fn the_limits_are_said_in_files_and_megabytes_and_the_names_of_the_keys_are_not_in_the_row() {
    let said = checkpoints_page::limits_words("50,000 files", "2,048 MiB", "50 MiB");
    // Mended to the new fact: the sentence is shorter (`A project over 50,000 files or 2,048 MiB gets none; ...`); what it must keep is the three limits, said in files and megabytes, and that a file over
    // its limit is left out. The pin of the two words `no checkpoints` is deleted (a pin of a word of the window: the sentence says `gets none` now, and no word of it is a fact of the logic).
    assert!(said.contains("50,000 files") && said.contains("2,048 MiB") && said.contains("a file over 50 MiB is left out"), "{said}");
    assert!(!said.contains("checkpoints_max") && !said.contains("config file"), "{said}");
    // The two copies of the sentence (the row and the search's list of rows) are one function: the numbers are the ones in force.
    let (files, size, one) = crate::chat_checkpoint::limit_words(&crate::checkpoint::Limits::from_config(&Config::default()));
    assert!(checkpoints_page::limits_words(&files, &size, &one).contains(&files));
}
