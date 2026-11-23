//! What the question of an archive says and asks for a Task on a branch that was there before it (b2988, `State::adopted`): the branch stays, so the question does not
//! promise that it goes, and commits that only the branch has are no risk, since they stay on a name that its person knows. Files that are not committed, and a status that
//! was not read, are what they always were.

use super::*;

fn adopted(changed: usize, alone: usize, ahead: usize, merged: bool) -> worktree::State {
    worktree::State { branch: Some("feature/room".to_string()), base: "main".to_string(), changed, ahead, alone, merged, adopted: true, ..Default::default() }
}

#[test]
fn the_question_names_the_branch_and_never_says_that_it_goes_when_the_branch_was_there_before_the_task() {
    let (words, how) = archive_words(&adopted(0, 0, 0, true), false);
    assert!(words.contains("feature/room") && !words.contains("goes too"), "{words}");
    assert!(matches!(how, Line::Good));
    // The same state of a branch that Cursio made is the sentence that it always was.
    let (words, _) = archive_words(&worktree::State { adopted: false, ..adopted(0, 0, 0, true) }, false);
    assert!(words.contains("goes too"), "{words}");
}

#[test]
fn commits_that_only_the_branch_has_are_no_risk_for_a_branch_that_was_there_and_files_are() {
    assert!(!archive_risky(&adopted(0, 2, 2, false), None), "the commits stay on the branch, which stays");
    assert!(archive_risky(&worktree::State { adopted: false, ..adopted(0, 2, 2, false) }, None), "on a branch that Cursio made they are the risk that they were");
    assert!(archive_risky(&adopted(1, 0, 0, false), None), "a file that is not committed is lost with the folder");
    assert!(archive_risky(&worktree::State { unread: true, ..adopted(0, 0, 0, true) }, None), "and so is what was not read");
    assert_eq!(archive_mode(false, &adopted(0, 2, 2, false), None), Mode::Remove, "nothing needs to be forced: the state is not at risk");
}
