//! `worktree list` is given no word: one that was typed was dropped and every worktree was listed, as if it had been a filter.

use super::*;

#[test]
fn a_word_after_list_is_refused_before_the_project_is_looked_at() {
    assert_eq!(list_tasks(&["feature".to_string()]), Err("cursio worktree list [--repo DIR] [--json]".to_string()));
}
