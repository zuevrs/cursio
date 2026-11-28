//! The chip of a Manager's helpers among the items of the strip (`tabs::with_helper_chips`, b1693): where it stands, what leaves the row for it, and where a tab behind it is found.

use super::*;

/// The nest of a Manager at `head` whose helpers are `kids`, of which `behind` are behind its chip.
fn nest(head: usize, behind: &[usize], kids: &[usize]) -> HelperChip {
    HelperChip { head, behind: behind.to_vec(), kids: kids.to_vec() }
}

#[test]
fn the_chip_stands_after_the_tab_of_its_manager_and_the_tabs_behind_it_leave_the_row() {
    let items = strip_items(&[None, None, None, None], 0, |_| false);
    let with = with_helper_chips(items, &[nest(0, &[1, 2], &[1, 2])]);
    assert_eq!(with, vec![Item::Tab(0), Item::Helpers { head: 0, tabs: vec![1, 2], stand: vec![] }, Item::Tab(3)]);
}

#[test]
fn a_chip_with_nothing_behind_it_still_stands_and_every_helper_stays_where_its_tab_is() {
    let items = strip_items(&[None, None, None], 0, |_| false);
    let with = with_helper_chips(items, &[nest(0, &[], &[1, 2])]);
    assert_eq!(with, vec![Item::Tab(0), Item::Helpers { head: 0, tabs: Vec::new(), stand: vec![1, 2] }, Item::Tab(1), Item::Tab(2)], "open: the chip and all the tabs");
}

#[test]
fn a_manager_that_is_no_tab_of_the_strip_has_no_chip_and_its_helpers_stay() {
    let a = Path::new("/a");
    let b = Path::new("/b");
    let items = strip_items(&[Some(a), Some(b), Some(b)], 2, |root| root == a);
    assert_eq!(items[0], Item::Folded { root: "/a".into(), tabs: vec![0] }, "the Manager's project is folded into a chip");
    let with = with_helper_chips(items.clone(), &[nest(0, &[1], &[1])]);
    assert_eq!(with, items, "so it has no tab to put the chip after, and the tab of the helper is not put away for it");
}

#[test]
fn a_tab_behind_the_chip_is_found_at_the_place_of_the_chip() {
    let with = with_helper_chips(strip_items(&[None, None, None, None], 0, |_| false), &[nest(0, &[1, 2], &[1, 2])]);
    assert_eq!(slot_of(&with, 0), Some(0));
    assert_eq!(slot_of(&with, 1), Some(1), "the chip that stands for it is brought into view");
    assert_eq!(slot_of(&with, 2), Some(1));
    assert_eq!(slot_of(&with, 3), Some(2));
}

#[test]
fn two_managers_have_a_chip_each() {
    let with = with_helper_chips(strip_items(&[None; 5], 0, |_| false), &[nest(0, &[1], &[1]), nest(2, &[3], &[3])]);
    assert_eq!(
        with,
        vec![Item::Tab(0), Item::Helpers { head: 0, tabs: vec![1], stand: vec![] }, Item::Tab(2), Item::Helpers { head: 2, tabs: vec![3], stand: vec![] }, Item::Tab(4)]
    );
}

#[test]
fn no_nests_leave_the_items_as_they_were() {
    let items = strip_items(&[None, None], 0, |_| false);
    assert_eq!(with_helper_chips(items.clone(), &[]), items);
}

#[test]
fn the_helpers_that_stay_in_the_strip_stand_right_after_the_chip_of_their_manager() {
    // Tab 0 is the Manager, 1 a tab of its project that nobody began, 2 and 3 helpers started after it (so they stand after tab 1 in the order of the tabs), 4 another tab.
    let items = strip_items(&[None; 5], 0, |_| false);
    let with = with_helper_chips(items, &[nest(0, &[2], &[2, 3])]);
    assert_eq!(
        with,
        vec![Item::Tab(0), Item::Helpers { head: 0, tabs: vec![2], stand: vec![3] }, Item::Tab(3), Item::Tab(1), Item::Tab(4)],
        "the helper that asks (3) is brought to the chip; the quiet one (2) is behind it; the tab nobody began stays where it was"
    );
}

#[test]
fn a_family_is_one_run_of_the_manager_its_chip_and_the_helpers_that_stay() {
    let with = with_helper_chips(strip_items(&[None; 6], 0, |_| false), &[nest(1, &[3], &[2, 3, 4])]);
    assert_eq!(with.len(), 6, "{with:?}");
    assert_eq!(family_runs(&with), vec![(1, 4)], "the tab of the Manager (1), its chip, and the two helpers that stand: the run is the items 1 to 4");
    let alone = with_helper_chips(strip_items(&[None; 3], 0, |_| false), &[nest(0, &[1, 2], &[1, 2])]);
    assert_eq!(family_runs(&alone), vec![(0, 1)], "a Manager with its helpers all behind the chip is a run of two");
    assert!(family_runs(&strip_items(&[None; 3], 0, |_| false)).is_empty(), "no chip, no run");
}

#[test]
fn two_families_are_two_runs_and_a_tab_between_them_is_in_neither() {
    let with = with_helper_chips(strip_items(&[None; 6], 0, |_| false), &[nest(0, &[], &[1]), nest(3, &[], &[4])]);
    // Tab 0, its chip and tab 1; tab 2 stands alone; tab 3, its chip and tab 4; tab 5 stands alone.
    assert_eq!(family_runs(&with), vec![(0, 2), (4, 6)], "{with:?}");
}
