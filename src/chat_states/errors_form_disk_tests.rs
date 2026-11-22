//! A disk with no room left is a state with a way out (b3386): the agent cannot write its session, its log or a file of the work, and says so in the words of the
//! system, whichever it is (`No space left on device`, `ENOSPC`, `os error 28`, the Windows `There is not enough space on the disk`, the `database or disk is full`
//! of SQLite). It was a stop with no reason, with nothing to do but to try again. It is a row of the table with a line of ours that says what happened and what to
//! do about it, and a text about the memory of the machine is not it. What is told is the cause that a text lands on, the one button of it and that the line has its
//! two sentences: the words are the table's own and are not told over again here.

use super::errors_form::{Cause, cause_of, parts_of};
use super::*;

const NOW: i64 = 1_760_000_000;

/// What a failure that the program prefixes with its own words is told as.
fn plain(said: &str) -> Plain {
    plain_error_for(&format!("it failed: {said}"), None, None, NOW)
}

/// The cause that `said` lands on.
fn cause(said: &str) -> Cause {
    cause_of(&parts_of(&format!("it failed: {said}")))
}

#[test]
fn a_full_disk_is_told_with_what_to_do_in_each_of_the_words_that_it_is_said_in_and_a_text_about_memory_is_not_it() {
    let line = Cause::DiskFull.line(&parts_of(""));
    assert!(line.contains(". "), "the cause, and then what to do about it: {line}");
    assert_ne!(line, Cause::Unknown.line(&parts_of("")));
    for said in [
        "ENOSPC: no space left on device, write",
        "Error: ENOSPC: no space left on device, open '/home/me/.claude/projects/x/session.jsonl'",
        "failed to write the rollout: No space left on device (os error 28)",
        "There is not enough space on the disk. (os error 112)",
        "There is not enough space on the disk.",
        "sqlite: database or disk is full",
        "cannot save the session: the disk is full",
    ] {
        assert_eq!(cause(said), Cause::DiskFull, "{said}");
        let told = plain(said);
        assert_eq!(told.line, line, "{said}");
        assert_eq!(told.action, Some(Action::TryAgain), "the same message goes again once there is room: {said}");
        assert_eq!(told.details, said, "what was said is whole behind more: {said}");
    }
    for said in [
        "Cannot allocate memory (os error 12)",
        "FATAL ERROR: JavaScript heap out of memory",
        "There is not enough memory available to run the command",
        "The disk image could not be opened",
    ] {
        assert_ne!(cause(said), Cause::DiskFull, "{said}");
        assert_ne!(plain(said).line, line, "{said}");
    }
}
