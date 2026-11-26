//! The chip of a Manager's helpers among the items of the strip (`tabs::with_helper_chips`, b1693): where it stands, what leaves the row for it, and where a tab behind it is found.

use super::*;

#[test]
fn the_chip_stands_after_the_tab_of_its_manager_and_the_tabs_behind_it_leave_the_row() {
    let items = strip_items(&[None, None, None, None], 0, |_| false);
    let with = with_helper_chips(items, &[(0, vec![1, 2])]);
    assert_eq!(with, vec![Item::Tab(0), Item::Helpers { head: 0, tabs: vec![1, 2] }, Item::Tab(3)]);
}

#[test]
fn a_chip_with_nothing_behind_it_still_stands_and_every_helper_stays_where_its_tab_is() {
    let items = strip_items(&[None, None, None], 0, |_| false);
    let with = with_helper_chips(items, &[(0, Vec::new())]);
    assert_eq!(with, vec![Item::Tab(0), Item::Helpers { head: 0, tabs: Vec::new() }, Item::Tab(1), Item::Tab(2)], "open: the chip and all the tabs");
}

#[test]
fn a_manager_that_is_no_tab_of_the_strip_has_no_chip_and_its_helpers_stay() {
    let a = Path::new("/a");
    let b = Path::new("/b");
    let items = strip_items(&[Some(a), Some(b), Some(b)], 2, |root| root == a);
    assert_eq!(items[0], Item::Folded { root: "/a".into(), tabs: vec![0] }, "the Manager's project is folded into a chip");
    let with = with_helper_chips(items.clone(), &[(0, vec![1])]);
    assert_eq!(with, items, "so it has no tab to put the chip after, and the tab of the helper is not put away for it");
}

#[test]
fn a_tab_behind_the_chip_is_found_at_the_place_of_the_chip() {
    let with = with_helper_chips(strip_items(&[None, None, None, None], 0, |_| false), &[(0, vec![1, 2])]);
    assert_eq!(slot_of(&with, 0), Some(0));
    assert_eq!(slot_of(&with, 1), Some(1), "the chip that stands for it is brought into view");
    assert_eq!(slot_of(&with, 2), Some(1));
    assert_eq!(slot_of(&with, 3), Some(2));
}

#[test]
fn two_managers_have_a_chip_each() {
    let with = with_helper_chips(strip_items(&[None; 5], 0, |_| false), &[(0, vec![1]), (2, vec![3])]);
    assert_eq!(with, vec![Item::Tab(0), Item::Helpers { head: 0, tabs: vec![1] }, Item::Tab(2), Item::Helpers { head: 2, tabs: vec![3] }, Item::Tab(4)]);
}

#[test]
fn no_nests_leave_the_items_as_they_were() {
    let items = strip_items(&[None, None], 0, |_| false);
    assert_eq!(with_helper_chips(items.clone(), &[]), items);
}
