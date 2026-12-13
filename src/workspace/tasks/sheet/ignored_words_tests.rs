//! The question of an archive does not promise that nothing is lost over a line that says that files go with the folder (`archive_words_with`): the promise is kept for a
//! Worktree whose files git keeps, and the sentence that is left says what is true of git's own.

use super::*;

fn state() -> worktree::State {
    worktree::State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), ..Default::default() }
}

#[test]
fn nothing_is_lost_is_said_only_where_no_file_that_git_ignores_may_be_missed() {
    let (calm, _) = archive_words_with(&state(), false, true);
    assert_eq!(calm, archive_words(&state(), false).0, "the promise is what the question always said");
    assert!(calm.contains("Nothing is lost"), "{calm}");
    let (words, how) = archive_words_with(&state(), false, false);
    assert!(!words.contains("Nothing is lost"), "a line that says a file goes is under it: {words}");
    assert!(words.contains("cursio/fix"), "the branch is still said to keep its commits: {words}");
    assert!(matches!(how, Line::Plain));
}

#[test]
fn a_merged_pull_request_keeps_the_same_rule() {
    let (calm, _) = archive_words_for_with(&state(), false, Some(12), true);
    assert!(calm.starts_with("Merged into main as #12.") && calm.contains("Nothing is lost"), "{calm}");
    let (words, how) = archive_words_for_with(&state(), false, Some(12), false);
    assert!(words.starts_with("Merged into main as #12.") && !words.contains("Nothing is lost"), "{words}");
    assert!(matches!(how, Line::Good));
}

#[test]
fn what_else_the_question_says_does_not_depend_on_the_promise() {
    for (changed, alone) in [(3, 0), (0, 2), (2, 1)] {
        let state = worktree::State { changed, alone, ..state() };
        assert_eq!(archive_words_with(&state, false, false).0, archive_words(&state, false).0, "{changed} changed, {alone} only here");
    }
}
