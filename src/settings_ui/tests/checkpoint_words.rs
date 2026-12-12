//! The Keep checkpoints row of the Agents page says what Undo goes back to and what it does without one, and not how git keeps a checkpoint or which key of the config file limits
//! a big project: those are the config file's own comments.

use super::*;

#[test]
fn the_row_says_nothing_of_how_git_keeps_a_checkpoint() {
    // Mended to the NEW fact: the sentence no longer carries the two limits (files, megabytes) but what Undo does without a checkpoint, so the pin that the numbers
    // that are in force stand in it is deleted (a pin of the words of the window). The pin that no word of the inside of git is said stays.
    let said = checkpoints_page::CHECKPOINTS_ABOUT;
    for git_word in ["git", "refs", "objects", "checkpoints_max", "config file"] {
        assert!(!said.contains(git_word), "{said:?} says {git_word:?}");
    }
}
