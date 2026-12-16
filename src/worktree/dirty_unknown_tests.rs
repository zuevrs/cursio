//! `worktree list --json` says `dirty: null`, and not `false`, of a task whose changes git did not tell: its `state` says "its changes could not be checked", and a
//! `false` beside those words said that nothing was in the folder.

use super::*;

#[test]
fn a_status_that_was_not_read_is_unknown_and_not_clean() {
    let unread = State { unread: true, ..State::default() };
    assert_eq!(dirty_of(Some(&unread)), None, "git said nothing of the files, so none is not what it said");
}

#[test]
fn a_status_that_was_read_says_whether_there_are_changes() {
    assert_eq!(dirty_of(Some(&State { changed: 2, ..State::default() })), Some(true));
    assert_eq!(dirty_of(Some(&State::default())), Some(false));
}

#[test]
fn a_folder_that_is_not_there_has_no_answer() {
    assert_eq!(dirty_of(None), None);
}
