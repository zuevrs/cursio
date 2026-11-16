//! The tabs a strip with a scope shows (`build311_horizontal_project_chip`): with one project picked, only its tabs stand in the strip, a pinned tab stays and the tab in front
//! is never left out. The window's part (the chip, the menu, what follows the front tab) is `workspace/strip_scope_tests.rs`.

use super::*;

fn projects<'a>(roots: &[&'a str]) -> Vec<Option<&'a Path>> {
    roots.iter().map(|root| (!root.is_empty()).then(|| Path::new(*root))).collect()
}

#[test]
fn with_no_scope_the_strip_is_what_it_was() {
    let tabs = projects(&["/a", "/a", "/b", "", "/a"]);
    let pinned = [false; 5];
    let folded = |root: &Path| root == Path::new("/a");
    for front in 0..5 {
        assert_eq!(strip_items_in(None, &tabs, &pinned, front, folded), strip_items(&tabs, front, folded), "front {front}");
    }
    assert!(strip_items_in(None, &[], &[], 0, |_| true).is_empty());
}

#[test]
fn a_scope_shows_the_tabs_of_its_project_and_no_other_and_no_chip_for_the_rest() {
    let tabs = projects(&["/a", "/b", "/a", "", "/b", "/a"]);
    let pinned = [false; 6];
    let items = strip_items_in(Some(Path::new("/a")), &tabs, &pinned, 2, |_| false);
    assert_eq!(items, [Item::Tab(0), Item::Tab(2), Item::Tab(5)], "the tabs of /a, in their order, and nothing for /b or for the tab of no project");
    // A tab in no project is of `All projects` only.
    let loose = strip_items_in(Some(Path::new("/b")), &tabs, &pinned, 1, |_| false);
    assert_eq!(loose, [Item::Tab(1), Item::Tab(4)]);
    // The places in the strip are the places among what it shows: a tab that is out has none.
    assert_eq!(slot_of(&items, 5), Some(2));
    assert_eq!(slot_of(&items, 1), None);
}

#[test]
fn a_fold_of_the_scopes_own_project_is_not_drawn_in_it() {
    let tabs = projects(&["/a", "/a", "/b"]);
    let items = strip_items_in(Some(Path::new("/a")), &tabs, &[false; 3], 0, |root| root == Path::new("/a"));
    assert_eq!(items, [Item::Tab(0), Item::Tab(1)], "a scope is a look at one project: its tabs are shown whole");
}

#[test]
fn a_pinned_tab_stays_whatever_its_project_is_and_the_front_tab_is_never_left_out() {
    // A pinned tab's project is none in what `strip_items` is given: it is no part of a fold, and here it stays for the pin.
    let tabs = projects(&["", "/b", "/a", "/b"]);
    let pinned = [true, false, false, false];
    assert_eq!(strip_items_in(Some(Path::new("/a")), &tabs, &pinned, 2, |_| false), [Item::Tab(0), Item::Tab(2)]);
    // The window moves the scope to the front tab's project at once; for the one frame before that, the tab in front is still in the strip.
    assert_eq!(strip_items_in(Some(Path::new("/a")), &tabs, &pinned, 3, |_| false), [Item::Tab(0), Item::Tab(2), Item::Tab(3)]);
    // A scope that no tab is of leaves the pinned ones and the one in front.
    assert_eq!(strip_items_in(Some(Path::new("/gone")), &tabs, &pinned, 1, |_| false), [Item::Tab(0), Item::Tab(1)]);
}

#[test]
fn what_is_out_of_scope_says_the_same_in_one_place() {
    let scope = Some(Path::new("/a"));
    assert!(!out_of_scope(None, Some(Path::new("/b")), false, false), "no scope leaves nothing out");
    assert!(!out_of_scope(scope, Some(Path::new("/a")), false, false));
    assert!(out_of_scope(scope, Some(Path::new("/b")), false, false));
    assert!(out_of_scope(scope, None, false, false), "a tab of no project is of All projects only");
    assert!(!out_of_scope(scope, Some(Path::new("/b")), true, false), "pinned stays");
    assert!(!out_of_scope(scope, None, false, true), "the front tab stays");
}
