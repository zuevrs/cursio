//! A helper that only finished never takes a Manager that is still at work out of its place in the list (`family::pulls_family`): where the list is by need, the family stands where the Manager
//! stands, and the helper is brought under it. A helper that asks or failed still stands first, and the family with it. No window is here.

use super::idle_tests::row as shell;
use super::*;
use crate::sidebar_nest::{Key, nested};

/// A tab with an agent in it that looks `look`.
fn agent(tab: u64, look: Look) -> Row {
    Row { look, agents: 1, ..shell(tab, None, Idle::Nothing) }
}

/// A helper in the tab `tab` that the pane `pane` of the tab `under` began.
fn helper(tab: u64, under: u64, pane: u32, look: Look) -> Row {
    Row { parent: Some(Parent { tab: under, pane }), started_by: Some("lead".to_string()), ..agent(tab, look) }
}

fn nothing(_: &Key) -> Option<bool> {
    None
}

/// The rows as the list lists them by need, with the helpers nested, as the tabs of the first of them.
fn by_need_listed(rows: &[Row]) -> Vec<usize> {
    let list = nested(rows, by_need(rows, sections(rows, false, &[])), nothing);
    list.iter().flat_map(|section| &section.groups).flat_map(|group| &group.rows).copied().collect()
}

#[test]
fn a_helper_that_finished_does_not_pull_a_working_manager_up_the_list() {
    // A working Manager (1) with a helper that finished (2), and another agent that works (0) before them in the tabs: the Manager keeps its place among the ones at work.
    let rows = [agent(0, Look::Working), agent(1, Look::Working), helper(2, 1, 8, Look::Done)];
    assert_eq!(by_need_listed(&rows), [0, 1, 2], "the family stays after the agent at work that stood before it");
}

#[test]
fn a_helper_that_asks_or_failed_still_takes_its_manager_up_the_list() {
    let asks = [agent(0, Look::Working), agent(1, Look::Working), helper(2, 1, 8, Look::Waiting)];
    assert_eq!(by_need_listed(&asks), [1, 2, 0], "what asks is first, and its Manager with it");
    let failed = [agent(0, Look::Working), agent(1, Look::Working), helper(2, 1, 8, Look::Error)];
    assert_eq!(by_need_listed(&failed), [1, 2, 0]);
}

#[test]
fn a_manager_that_does_not_work_is_taken_up_by_the_end_of_its_helper() {
    // The Manager has said nothing, so the end of its helper is news and the family stands where the helper stands.
    let rows = [agent(0, Look::Working), agent(1, Look::Idle), helper(2, 1, 8, Look::Done)];
    assert_eq!(by_need_listed(&rows), [1, 2, 0]);
}

#[test]
fn every_row_of_a_family_is_listed_once_whichever_helper_pulls() {
    let rows = [agent(0, Look::Working), helper(1, 0, 8, Look::Done), helper(2, 0, 8, Look::Working), helper(3, 0, 8, Look::Waiting), helper(4, 0, 8, Look::Done)];
    let mut listed = by_need_listed(&rows);
    assert_eq!(listed.first(), Some(&0), "the Manager heads its family");
    listed.sort_unstable();
    assert_eq!(listed, [0, 1, 2, 3, 4]);
}
