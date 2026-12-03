//! The name as the file holds it (`fold::dashed` and `fold::held`, b4922): the one form that the places which cut a name and the places which compare names ask, in place of the six copies of it that
//! each did their own and could come apart.

use super::{dashed, held};
use crate::config::rig_held;

#[test]
fn the_words_of_a_name_are_joined_by_one_dash_whatever_parted_them() {
    assert_eq!(dashed("fix  login\tform\n"), "fix-login-form");
    assert_eq!(dashed("  box "), "box");
    assert_eq!(dashed("a-b"), "a-b");
    assert_eq!(dashed(""), "");
    assert_eq!(dashed(" \t\n"), "");
}

#[test]
fn two_names_are_one_when_they_differ_only_by_spaces_and_case_and_the_spelling_of_a_letter() {
    assert_eq!(held("My Mac"), held("my-mac"));
    assert_eq!(held("Box  Two"), held("box two"));
    // A letter written as itself and as a letter and its mark apart is one letter.
    assert_eq!(held("caf\u{e9}"), held("cafe\u{301}"));
    assert_ne!(held("box-1"), held("box-2"));
}

#[test]
fn the_name_of_a_pane_and_the_name_of_a_task_are_cut_by_the_same_join() {
    for typed in ["fix  login form", " fix\tlogin\nform ", "fix-login-form"] {
        assert_eq!(crate::wire::tidy_name(typed).as_deref(), Some("fix-login-form"), "{typed:?}");
        assert_eq!(crate::worktree::tidy_name(typed), Ok("fix-login-form".to_string()), "{typed:?}");
    }
}

#[test]
fn a_schedule_name_is_held_as_the_word_of_a_pane_and_so_a_slash_is_a_dash_in_it_and_in_no_other_name() {
    assert_eq!(rig_held("Nightly Build"), rig_held("nightly-build"));
    // The name of a pane that a schedule runs in is cut at a slash, so a schedule's name has none.
    assert_eq!(rig_held("a/b"), rig_held("a-b"));
    assert_ne!(held("a/b"), held("a-b"), "the name of a computer keeps its slash");
}
