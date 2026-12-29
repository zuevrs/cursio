//! What a Manager is told when Claude's sandbox makes a Worktree fail: a sandbox that the person turned on in Claude Code makes the project's `.git` read-only to the
//! commands that Claude runs, so `git worktree add` fails, and so does a helper's commit. The refusal is then said with the two ways round it, only under Claude Code and only
//! for a refusal that reads as a write that was not allowed; the built-in skill says the same in a clause of its own (`library/sandbox_note_tests.rs`).

use super::*;

const READ_ONLY: &str = "could not create work tree dir '/p/.cursio/wt/x': Read-only file system";
const NOT_PERMITTED: &str = "unable to create '/p/.git/worktrees/x/HEAD': Operation not permitted";

#[test]
fn a_worktree_that_a_write_refused_under_claude_code_is_told_with_what_the_sandbox_does_and_the_two_ways_round_it() {
    for complaint in [READ_ONLY, NOT_PERMITTED] {
        let said = cannot_make(complaint, true);
        assert!(said.starts_with(&format!("cannot make a worktree of the project: {complaint} (")), "{said}");
        for words in ["Claude's sandbox", "read-only", "the `worktree_new` tool", "`sandbox.excludedCommands`", "`cursio`"] {
            assert!(said.contains(words), "{words:?} is not in: {said}");
        }
        assert!(said.is_ascii() && !said.contains('\n'), "a line, in plain letters: {said:?}");
    }
}

#[test]
fn another_refusal_or_another_agent_gets_the_line_of_git_alone() {
    // A branch that exists is not a sandbox.
    assert_eq!(cannot_make("a branch named 'x' already exists", true), "cannot make a worktree of the project: a branch named 'x' already exists");
    // And a command that Claude Code does not run is not told of its sandbox.
    assert_eq!(cannot_make(READ_ONLY, false), format!("cannot make a worktree of the project: {READ_ONLY}"));
}

#[test]
fn the_words_of_the_refusal_are_found_in_any_case() {
    assert!(cannot_make("READ-ONLY FILE SYSTEM", true).contains("sandbox.excludedCommands"));
    assert!(cannot_make("operation NOT permitted", true).contains("sandbox.excludedCommands"));
}
