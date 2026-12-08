//! The end of a helper and the place of its family (`pulls_family`): a helper that finished never lifts a parent that is still at work above the other panes that are at work, while one that
//! asks or failed always does. A plain function of the list of panes, so no window is opened.

use super::*;
use crate::rail::Look;

fn pane(parent: Option<usize>, look: Look) -> Pane {
    Pane { parent, look, here: true, opened: None }
}

fn order(panes: &[Pane]) -> Vec<usize> {
    lines(panes).iter().map(|line| line.at).collect()
}

#[test]
fn only_the_end_of_a_helper_of_a_parent_at_work_is_kept_from_pulling_its_family() {
    assert!(!pulls_family(Look::Done, Look::Working));
    for parent in [Look::Idle, Look::Done, Look::Waiting, Look::Error] {
        assert!(pulls_family(Look::Done, parent), "a parent that does not work is told of the end of its helper");
    }
    for look in [Look::Waiting, Look::Error, Look::Working, Look::Idle] {
        assert!(pulls_family(look, Look::Working), "{look:?} is not an end that waits");
    }
}

#[test]
fn a_family_whose_parent_works_keeps_its_place_when_a_helper_finishes() {
    // 0 works alone; 1 works and began 2, which finished, and 3, which works.
    let panes = [pane(None, Look::Working), pane(None, Look::Working), pane(Some(1), Look::Done), pane(Some(1), Look::Working)];
    assert_eq!(order(&panes), [0, 1, 2, 3], "the family stays after the pane at work that stood before it");
}

#[test]
fn a_family_is_lifted_by_a_helper_that_asks_or_failed_and_by_the_end_of_a_helper_of_a_parent_that_does_not_work() {
    let asks = [pane(None, Look::Working), pane(None, Look::Working), pane(Some(1), Look::Waiting), pane(Some(1), Look::Working)];
    assert_eq!(order(&asks), [1, 2, 3, 0]);
    let failed = [pane(None, Look::Working), pane(None, Look::Working), pane(Some(1), Look::Error), pane(Some(1), Look::Working)];
    assert_eq!(order(&failed), [1, 2, 3, 0]);
    let quiet_parent = [pane(None, Look::Working), pane(None, Look::Idle), pane(Some(1), Look::Done), pane(Some(1), Look::Working)];
    assert_eq!(order(&quiet_parent), [1, 2, 3, 0]);
}

#[test]
fn a_helper_of_a_helper_is_held_back_by_the_helper_that_began_it() {
    // 1 works and began 2, which works and began 3, which finished: the end of 3 is the end of a helper of a pane at work, so the family stays after 0. Under the head the end
    // of 3 still stands before 2, which works, as everything that finished does.
    let panes = [pane(None, Look::Working), pane(None, Look::Working), pane(Some(1), Look::Working), pane(Some(2), Look::Done)];
    assert_eq!(order(&panes), [0, 1, 3, 2]);
}
