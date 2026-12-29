//! What a failed git is quoted as in a line (`Said::complaint`): the reason, and not what git said it was doing before it failed. A helper's
//! Worktree that cannot be made is refused with this line (`helper_worktree.rs`), and a Task that a person starts says the same.

use super::*;

fn said(err: &str) -> String {
    Said { ok: false, out: String::new(), err: err.to_string() }.complaint()
}

#[test]
fn the_line_git_calls_fatal_comes_before_the_line_that_says_what_it_was_doing() {
    let worktree_add = "Preparing worktree (new branch 'cursio/review')\nfatal: a branch named 'cursio/review' already exists\n";
    assert_eq!(said(worktree_add), "a branch named 'cursio/review' already exists");
    assert_eq!(said("Preparing worktree (new branch 'x')\nerror: could not lock config file .git/config: File exists\n"), "could not lock config file .git/config: File exists");
    // The first fatal line is the one, and an indented one is read as it is written.
    assert_eq!(said("hint: use -f\n  fatal: first\nfatal: second\n"), "first");
}

#[test]
fn a_git_that_says_no_reason_is_quoted_by_its_first_line_as_it_was() {
    assert_eq!(said("Preparing worktree (detached HEAD abc)\n"), "Preparing worktree (detached HEAD abc)");
    assert_eq!(said("warning: one\nwarning: two\n"), "warning: one");
    assert_eq!(said("\n \n"), "git failed without saying why");
}
