//! What a drop on a project does with the tabs that are carried to it (`join_project`, b4266): the list's heading of a project, the chip of its folded tabs, and the lines that move a tab to a
//! project (the tab's menu and the palette) all ask this one function, so that every way to a project lands the same. The numbers are of the places of the tabs, read here without a window;
//! `workspace/tab_ops.rs` has the window's part and `workspace/heading_drop_window_tests.rs` the drop itself.

use super::*;

/// A tab that is in the project `group` because its shell is (no link), or in none when `group` is empty.
fn tab(group: &str) -> Standing<'_> {
    let at = (!group.is_empty()).then(|| Path::new(group));
    Standing { pinned: false, sectioned: false, group: at, natural: at, kept: None }
}

/// The same, pinned.
fn pinned(group: &str) -> Standing<'_> {
    Standing { pinned: true, ..tab(group) }
}

/// A tab that is kept with `kept` while its shell is in the project `natural`.
fn linked<'a>(kept: &'a str, natural: &'a str) -> Standing<'a> {
    Standing { pinned: false, sectioned: false, group: Some(Path::new(kept)), natural: (!natural.is_empty()).then(|| Path::new(natural)), kept: Some(Path::new(kept)) }
}

/// The tabs `a`, `b`, `c` ... as an order of old places says they stand.
fn letters(order: &[usize]) -> String {
    order.iter().map(|at| char::from(b'a' + u8::try_from(*at).expect("a few tabs"))).collect()
}

fn link(root: &str) -> Option<PathBuf> {
    Some(PathBuf::from(root))
}

#[test]
fn a_tab_that_is_in_no_project_joins_one_after_the_last_tab_of_it_and_is_kept_with_it() {
    // a b a (none) b: the tab in no project goes to /b, which has its last tab at the end.
    let tabs = [tab("/a"), tab("/b"), tab("/a"), tab(""), tab("/b")];
    let joining = join_project(&tabs, &[3], Path::new("/b")).expect("it changes places");
    assert_eq!(joining.order, [0, 1, 2, 4, 3], "after the last tab of /b");
    assert_eq!(joining.joined, [3]);
    assert_eq!(joining.kept, [(3, link("/b"))], "and kept with it, so it stays there whatever its shell does");
}

#[test]
fn the_old_chip_cases_land_where_they_did() {
    // What `place_in` said for the chip of a folded project (the strip's drop, which this takes the place of): the first tab, of /a, to /b: after the last of /b.
    let tabs = [tab("/a"), tab("/b"), tab("/a"), tab(""), tab("/b")];
    assert_eq!(join_project(&tabs, &[0], Path::new("/b")).map(|joining| joining.order), Some(vec![1, 2, 3, 4, 0]));
    // The last one, of /b, to /a: after the last tab of /a.
    assert_eq!(join_project(&tabs, &[4], Path::new("/a")).map(|joining| joining.order), Some(vec![0, 1, 2, 4, 3]));
    // The other /b tab to /a, which stands before it: it is moved back to just after /a.
    assert_eq!(join_project(&tabs, &[1], Path::new("/a")).map(|joining| joining.order), Some(vec![0, 2, 1, 3, 4]));
}

#[test]
fn a_tab_that_stands_where_it_would_be_put_still_takes_the_link() {
    // a a (none): the last tab goes to /a and already stands after the last tab of it; the order does not change and the link does, which is a change.
    let tabs = [tab("/a"), tab("/a"), tab("")];
    let joining = join_project(&tabs, &[2], Path::new("/a")).expect("it is kept with the project from now on");
    assert_eq!(joining.order, [0, 1, 2]);
    assert_eq!(joining.kept, [(2, link("/a"))]);
}

#[test]
fn a_tab_kept_with_another_project_is_let_go_of_when_it_is_dropped_on_the_one_its_shell_is_in() {
    // The tab is kept with /b while its shell is in /a: on the heading of /a it goes home, which is no link at all.
    let tabs = [tab("/a"), linked("/b", "/a"), tab("/b")];
    let joining = join_project(&tabs, &[1], Path::new("/a")).expect("it goes home");
    assert_eq!(joining.kept, [(1, None)], "let go of: its shell is in /a");
    assert_eq!(joining.order, [0, 1, 2], "it stands after the last tab of /a already");
    // Dropped on a third project it is kept with that one instead.
    let joining = join_project(&tabs, &[1], Path::new("/c"));
    assert_eq!(joining.map(|joining| joining.kept), Some(vec![(1, link("/c"))]), "a project with no tab of its own here still takes it");
}

#[test]
fn a_tab_that_is_in_the_project_already_changes_nothing() {
    let tabs = [tab("/a"), tab("/a"), tab("/b")];
    assert_eq!(join_project(&tabs, &[0], Path::new("/a")), None, "its own heading is no place to carry it to");
    assert_eq!(join_project(&tabs, &[0, 1], Path::new("/a")), None, "nor is it for a block that is all of it");
    // Kept with it counts as in it, whichever shell the tab has.
    let tabs = [tab("/a"), linked("/a", "/b")];
    assert_eq!(join_project(&tabs, &[1], Path::new("/a")), None);
}

#[test]
fn a_pinned_tab_takes_no_project_from_a_heading_it_only_moves() {
    // A pinned tab stays among the pinned, as it does when it is carried among the rows of another project: a heading is no place among them, so nothing is done.
    let tabs = [pinned("/a"), tab("/b"), tab("/b")];
    assert_eq!(join_project(&tabs, &[0], Path::new("/b")), None);
    let tabs = [pinned("/a"), pinned(""), tab("/b")];
    assert_eq!(join_project(&tabs, &[0, 1], Path::new("/b")), None, "a block of pinned tabs the same");
}

#[test]
fn the_pinned_tabs_of_a_project_are_not_the_place_to_stand_after() {
    // /b has a pinned tab at the front and none among the rest: the tab that joins it has nothing to stand after among the tabs that are not pinned, so it keeps its place and takes the link.
    let tabs = [pinned("/b"), tab("/a"), tab("/c")];
    let joining = join_project(&tabs, &[2], Path::new("/b")).expect("it takes the link");
    assert_eq!(joining.order, [0, 1, 2]);
    assert_eq!(joining.kept, [(2, link("/b"))]);
    // With a tab of /b among the rest it stands after that one, and the pinned one is of no account.
    let tabs = [pinned("/b"), tab("/b"), tab("/a"), tab("/c")];
    assert_eq!(join_project(&tabs, &[3], Path::new("/b")).map(|joining| joining.order), Some(vec![0, 1, 3, 2]));
}

#[test]
fn a_block_joins_together_after_the_last_tab_in_the_order_it_had() {
    // a b c a c, with b and c (the tabs 1 and 2) carried to /a: they stand after its last tab (3), together, b before c, and each is kept with /a.
    let tabs = [tab("/a"), tab("/b"), tab("/c"), tab("/a"), tab("/c")];
    let joining = join_project(&tabs, &[1, 2], Path::new("/a")).expect("they join");
    assert_eq!(letters(&joining.order), "adbce");
    assert_eq!(joining.joined, [1, 2]);
    assert_eq!(joining.kept, [(1, link("/a")), (2, link("/a"))]);
    // The order that the carried places are given in is not the order they stand in.
    assert_eq!(join_project(&tabs, &[2, 1], Path::new("/a")), Some(joining));
}

#[test]
fn a_block_that_holds_a_tab_of_the_project_leaves_that_one_where_it_is() {
    // a b a c, with b (1) and the second a (2) carried to /a: the one that is in /a stays, and b comes after it.
    let tabs = [tab("/a"), tab("/b"), tab("/a"), tab("/c")];
    let joining = join_project(&tabs, &[1, 2], Path::new("/a")).expect("b joins");
    assert_eq!(letters(&joining.order), "acbd");
    assert_eq!(joining.joined, [1], "the tab that is in the project is not moved");
    assert_eq!(joining.kept, [(1, link("/a"))]);
}

#[test]
fn a_place_that_is_not_there_is_left_out() {
    let tabs = [tab("/a"), tab("/b")];
    assert_eq!(join_project(&tabs, &[9], Path::new("/a")), None);
    assert_eq!(join_project(&tabs, &[], Path::new("/a")), None);
    assert_eq!(join_project(&[], &[0], Path::new("/a")), None);
    assert_eq!(join_project(&tabs, &[9, 1], Path::new("/a")).map(|joining| joining.joined), Some(vec![1]));
}

#[test]
fn a_tab_in_a_section_of_the_persons_own_joins_even_its_own_project_and_leaves_the_section() {
    // a (a, in the section "Review") a: the list shows the second tab apart from /a, so a drop on the heading of /a brings it in after the last tab of /a, and that is a change although its link
    // stays what it was.
    let tabs = [tab("/a"), Standing { sectioned: true, ..tab("/a") }, tab("/a")];
    let joining = join_project(&tabs, &[1], Path::new("/a")).expect("it leaves the section");
    assert_eq!(joining.joined, [1]);
    assert_eq!(joining.order, [0, 2, 1], "after the last tab that is with /a, which the tab of the section is not");
    assert!(joining.kept.is_empty(), "the link is what it was");
    // Its stand after the tabs of the project does not make the other two a block that is in the way: the tabs of /a that are not in a section stay where they are.
    let tabs = [tab("/a"), tab("/a"), Standing { sectioned: true, ..tab("/a") }];
    let joining = join_project(&tabs, &[2], Path::new("/a")).expect("it leaves the section where it stands");
    assert_eq!(joining.order, [0, 1, 2]);
}
