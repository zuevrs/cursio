//! Which tabs of the strip are helpers of which Manager, and which of them stand behind the Manager's chip (`strip_nest`, b1693): the model alone, as numbers of tabs and how each looks.

use super::*;
use std::cell::RefCell;

fn tab(id: u64, parent: Option<(u64, u32)>, look: Look) -> Tab {
    Tab { id, parent, look, pinned: false }
}

fn pinned(mut tab: Tab) -> Tab {
    tab.pinned = true;
    tab
}

fn said(_: &Key) -> Option<bool> {
    None
}

/// A Manager (tab 1, which began its helpers from its pane 10) and the tabs of the helpers that stand as `looks` say, 2 and on.
fn family(manager: Look, looks: &[Look]) -> Vec<Tab> {
    let mut tabs = vec![tab(1, None, manager)];
    for (at, look) in looks.iter().enumerate() {
        tabs.push(tab(2 + at as u64, Some((1, 10)), *look));
    }
    tabs
}

#[test]
fn a_manager_with_helpers_is_one_nest_that_counts_them_and_those_that_ask() {
    let mut tabs = family(Look::Working, &[Look::Waiting, Look::Working]);
    tabs.push(tab(9, None, Look::Idle));
    let found = nests(&None, &tabs, 1, said);
    assert_eq!(
        found,
        vec![Nest { head: 1, kids: vec![2, 3], away: vec![3], asking: 1, working: 1, folded: true, key: (None, 10) }],
        "one nest, two helpers, one of them asking: the one that asks stays a tab, the one that only works is behind the chip"
    );
}

#[test]
fn one_helper_that_asks_does_not_bring_the_other_four_out_of_the_chip() {
    // His A1146c: five helpers and one ask made six tabs and `6 v` in the strip. The list opens a line by itself while one asks (`family::folded`); the strip does not.
    let tabs = family(Look::Working, &[Look::Idle, Look::Idle, Look::Waiting, Look::Working, Look::Idle]);
    let found = nests(&None, &tabs, 1, said);
    assert!(found[0].folded, "the person said nothing: the strip folds");
    assert_eq!(found[0].away, vec![2, 3, 5, 6], "the four that do not ask are behind the chip");
    assert_eq!(found[0].kids.len(), 5, "and the chip still counts all five");
    assert_eq!(found[0].asking, 1);
    assert_eq!(found[0].working, 1, "and the chip knows that one of the helpers is at work, for the loader it shows when none asks");
    assert!(!crate::family::folded(&[Look::Idle, Look::Idle, Look::Waiting, Look::Working, Look::Idle], None), "the list's own rule is the other one and is not touched");
}

#[test]
fn tabs_that_began_nothing_and_were_not_begun_make_no_nest() {
    let tabs = [tab(1, None, Look::Idle), tab(2, None, Look::Working)];
    assert!(nests(&None, &tabs, 1, said).is_empty());
    assert!(nests(&None, &[], 0, said).is_empty());
}

#[test]
fn helpers_that_all_rest_fold_by_themselves_and_every_one_of_them_leaves_the_strip() {
    let tabs = family(Look::Working, &[Look::Idle, Look::Idle]);
    let found = nests(&None, &tabs, 1, said);
    assert_eq!(found.len(), 1);
    assert!(found[0].folded, "no word from the person: folded once every helper is at rest");
    assert_eq!(found[0].away, vec![2, 3], "both are quiet");
    assert_eq!(found[0].kids, vec![2, 3], "and the chip still counts both");
}

#[test]
fn a_folded_line_keeps_the_tab_that_asks_and_the_one_that_finished_unseen_and_puts_the_rest_away() {
    let tabs = family(Look::Working, &[Look::Waiting, Look::Idle, Look::Done, Look::Working]);
    let found = nests(&None, &tabs, 1, |_| Some(false));
    assert_eq!(found.len(), 1);
    assert!(found[0].folded, "the person folded it");
    assert_eq!(found[0].away, vec![3, 5], "what is quiet or works goes behind the chip; the helper that asks (2) and the one that ended unseen (4) stay");
    assert_eq!(found[0].asking, 1);
}

#[test]
fn the_tab_in_front_is_never_put_away() {
    let tabs = family(Look::Working, &[Look::Idle, Look::Idle]);
    let found = nests(&None, &tabs, 2, said);
    assert_eq!(found[0].away, vec![3], "the helper in front stays where the keyboard is, the other goes");
}

#[test]
fn what_the_person_chose_wins_over_what_the_helpers_do() {
    let at_rest = family(Look::Working, &[Look::Idle, Look::Idle]);
    let open = nests(&None, &at_rest, 1, |_| Some(true));
    assert!(!open[0].folded && open[0].away.is_empty(), "opened by hand, nothing is put away though all rest");
    let working = family(Look::Working, &[Look::Working, Look::Working]);
    let folded = nests(&None, &working, 1, |_| Some(false));
    assert!(folded[0].folded, "folded by hand, though they work");
    assert_eq!(folded[0].away, vec![2, 3]);
}

#[test]
fn the_fold_is_kept_by_the_key_that_the_vertical_list_and_the_sessions_panel_keep_it_by() {
    let tabs = family(Look::Working, &[Look::Idle]);
    let asked: RefCell<Vec<Key>> = RefCell::new(Vec::new());
    let found = nests(&Some("box".to_string()), &tabs, 1, |key| {
        asked.borrow_mut().push(key.clone());
        None
    });
    assert_eq!(found[0].key, (Some("box".to_string()), 10), "the computer and the pane of the Manager that began the first helper");
    assert_eq!(*asked.borrow(), vec![(Some("box".to_string()), 10)], "and that is the key the memory of the fold is asked by");
}

#[test]
fn a_pinned_tab_is_in_no_nest() {
    let mut tabs = family(Look::Working, &[Look::Idle, Look::Idle]);
    tabs[2] = pinned(tabs[2].clone());
    let found = nests(&None, &tabs, 1, said);
    assert_eq!(found[0].kids, vec![2], "a pinned helper stands in the row of the pinned and is no part of the line");
    let mut manager_pinned = family(Look::Working, &[Look::Idle]);
    manager_pinned[0] = pinned(manager_pinned[0].clone());
    assert!(nests(&None, &manager_pinned, 1, said).is_empty(), "a pinned Manager nests nothing");
}

#[test]
fn a_helper_of_a_helper_stands_behind_the_chip_of_the_head_of_the_line() {
    let tabs = [tab(1, None, Look::Working), tab(2, Some((1, 10)), Look::Idle), tab(3, Some((2, 20)), Look::Idle)];
    let found = nests(&None, &tabs, 1, said);
    assert_eq!(found.len(), 1, "one level: the helper that began a helper is no Manager of a nest of its own");
    assert_eq!(found[0].head, 1);
    assert_eq!(found[0].kids, vec![2, 3]);
    assert_eq!(found[0].key, (None, 10));
}

#[test]
fn a_helper_whose_manager_has_no_tab_here_is_no_kid() {
    let tabs = [tab(1, None, Look::Working), tab(2, Some((99, 10)), Look::Idle)];
    assert!(nests(&None, &tabs, 1, said).is_empty(), "the Manager's tab is not in this strip's tabs");
}

#[test]
fn two_managers_have_a_nest_each_in_the_order_of_the_strip() {
    let tabs = [tab(1, None, Look::Working), tab(2, Some((1, 10)), Look::Idle), tab(3, None, Look::Working), tab(4, Some((3, 30)), Look::Waiting), tab(5, Some((3, 30)), Look::Idle)];
    let found = nests(&None, &tabs, 1, said);
    assert_eq!(found.iter().map(|nest| nest.head).collect::<Vec<_>>(), vec![1, 3]);
    assert_eq!(found[1].asking, 1);
    assert!(found[1].folded, "one of them asks: the strip folds it all the same");
    assert_eq!(found[1].away, vec![5], "the one that asks stays a tab, the one at rest is behind the chip");
    assert!(found[0].folded, "the first line rests");
}
