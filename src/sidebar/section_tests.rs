//! The sections that a person makes in the vertical list (`list_memory`): a tab put in a section stands with that section's tabs of whatever project, the sections come after the pinned group
//! in the order that the person gave and before the projects, and the places that tell groups apart (a closed tab's picture, a family of helpers) tell a section from a project. The model has no
//! window in it: these are the groups it hands the window.

use super::idle_tests::row as shell;
use super::*;
use crate::config::ListSort;
use crate::sidebar_nest::{Nest, nest_of, nested};

/// A tab with its project and the section it is in.
fn tab(tab: u64, title: &str, project: Option<&str>, section: Option<&str>) -> Row {
    Row { title: title.to_string(), project: project.map(PathBuf::from), kept: Kept { section: section.map(str::to_string), ..Kept::default() }, ..shell(tab, None, Idle::Nothing) }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

/// The list as the window makes it for the plain list: the groups, the order of the person's sections, then the sort, as `sidebar_sections_counted` does.
fn listed(rows: &[Row], sort: ListSort, sections_of: &[&str], show_empty: bool) -> Vec<Section> {
    let places = places_by(rows, sort);
    let list = sorted(sections(rows, false, &[]), sort, |at| places[at]);
    in_section_order(list, &names(sections_of), show_empty)
}

/// `(name, rows)` of each group of this computer, from the top.
fn groups_of(rows: &[Row], sort: ListSort, sections_of: &[&str], show_empty: bool) -> Vec<(String, Vec<usize>)> {
    listed(rows, sort, sections_of, show_empty)[0].groups.iter().map(|group| (group.name.clone(), group.rows.clone())).collect()
}

#[test]
fn a_tab_in_a_section_leaves_its_project_and_a_pinned_tab_stays_pinned() {
    let mut pinned = tab(3, "pinned", Some("/work/a"), Some("Review"));
    pinned.pinned = true;
    let rows = [tab(0, "one", Some("/work/a"), Some("Review")), tab(1, "two", Some("/work/a"), None), tab(2, "three", Some("/work/b"), Some("Review")), pinned];
    let groups = groups_of(&rows, ListSort::Tabs, &["Review"], true);
    assert_eq!(groups.len(), 3, "{groups:?}");
    assert_eq!(groups[0], (tr!(PINNED).to_string(), vec![3]), "a pinned tab is in the pinned group, whatever section it was put in");
    assert_eq!(groups[1], ("Review".to_string(), vec![0, 2]), "the tabs of two projects are one section, in the order of the tabs");
    assert_eq!(groups[2], ("a".to_string(), vec![1]), "the tab that is in no section stays with its project");
}

#[test]
fn the_sections_stand_in_the_order_of_the_person_and_an_empty_one_is_a_place_to_drop_on() {
    let rows = [tab(0, "x", Some("/work/a"), Some("B")), tab(1, "y", Some("/work/a"), None)];
    let with_empty = listed(&rows, ListSort::Tabs, &["A", "B", "C"], true);
    let heads: Vec<(&str, usize)> = with_empty[0].groups.iter().map(|group| (group.name.as_str(), group.rows.len())).collect();
    assert_eq!(heads, [("A", 0), ("B", 1), ("C", 0), ("a", 1)], "all the sections of the person, then the projects");
    assert!(with_empty[0].groups.iter().all(|group| group.headed), "a list of several groups names each of them");
    let without = listed(&rows, ListSort::Tabs, &["A", "B", "C"], false);
    let heads: Vec<&str> = without[0].groups.iter().map(|group| group.name.as_str()).collect();
    assert_eq!(heads, ["B", "a"], "a section with no tab in it is not listed where the list is only what goes on");
}

#[test]
fn the_pinned_group_and_the_sections_stand_first_whatever_the_sort_says() {
    let mut pinned = Row { kept: Kept { updated: Some(99_999), opened: Some(1), ..Kept::default() }, ..tab(0, "pinned", Some("/work/a"), None) };
    pinned.pinned = true;
    let kept = |updated: u64, opened: u64, section: Option<&str>| Kept { updated: Some(updated), opened: Some(opened), section: section.map(str::to_string) };
    let rows = [
        pinned,
        Row { kept: kept(99_000, 2, Some("Review")), ..tab(1, "in review", Some("/work/a"), Some("Review")) },
        Row { kept: kept(5, 3, Some("Later")), ..tab(2, "later one", Some("/work/b"), Some("Later")) },
        Row { kept: kept(0, 4, None), ..tab(3, "fresh", Some("/work/c"), None) },
    ];
    for sort in [ListSort::Tabs, ListSort::Updated, ListSort::Created, ListSort::Title] {
        let groups = groups_of(&rows, sort, &["Later", "Review"], true);
        let heads: Vec<&str> = groups.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(heads, [tr!(PINNED), "Later", "Review", "c"], "pinned, the sections in the order of the person, the projects: {sort:?}");
    }
}

#[test]
fn the_list_of_what_needs_the_person_keeps_the_sections_after_the_pinned_group_in_their_order() {
    let rows = [
        Row { look: Look::Working, agents: 1, ..tab(0, "busy", Some("/work/a"), None) },
        Row { look: Look::Waiting, agents: 1, ..tab(1, "asks", Some("/work/b"), Some("Later")) },
        Row { look: Look::Working, agents: 1, ..tab(2, "works", Some("/work/c"), Some("Review")) },
    ];
    let list = by_need(&rows, sections(&rows, true, &[]));
    let list = in_section_order(list, &names(&["Review", "Later"]), false);
    let heads: Vec<&str> = list[0].groups.iter().map(|group| group.name.as_str()).collect();
    assert_eq!(heads, ["Review", "Later", "a"], "the sections stand in the order of the person even where the other asks first");
}

#[test]
fn a_list_of_one_project_has_no_heading_until_a_section_stands_beside_it() {
    let rows = [tab(0, "x", Some("/work/a"), None), tab(1, "y", Some("/work/a"), None)];
    let plain = sections(&rows, false, &[]);
    assert!(!plain[0].groups[0].headed, "the rule that was: one group needs no name");
    let still = in_section_order(plain, &[], true);
    assert!(!still[0].groups[0].headed, "no section, no change");
    let beside = in_section_order(sections(&rows, false, &[]), &names(&["Review"]), true);
    assert_eq!(beside[0].groups.len(), 2);
    assert!(beside[0].groups.iter().all(|group| group.headed), "two groups are told apart by their names");
    let rows = [tab(0, "x", Some("/work/a"), Some("Review"))];
    let alone = sections(&rows, false, &[]);
    assert!(alone[0].groups[0].headed, "a section's name is news even when it is the only group");
}

#[test]
fn a_section_is_never_mistaken_for_the_tabs_of_no_project_when_a_closed_tab_is_drawn_where_it_was() {
    let rows = [tab(0, "x", None, Some("Review")), tab(1, "y", None, None), tab(2, "z", None, Some("Later"))];
    let list = in_section_order(sections(&rows, false, &[]), &names(&["Review", "Later"]), true);
    let keys: Vec<_> = list[0].groups.iter().map(Group::key).collect();
    assert_eq!(keys.len(), 3);
    assert!(keys[0] != keys[1] && keys[1] != keys[2] && keys[0] != keys[2], "each group has a key of its own: {keys:?}");
    let first = anchor_of(&rows, &list, 0).unwrap();
    let none = anchor_of(&rows, &list, 1).unwrap();
    assert_ne!((first.0, first.1.clone()), (none.0, none.1.clone()), "the tab of a section is not placed with the tabs of no project");
    assert_eq!((none.0, none.1), (false, None), "and the group of no project is keyed as it always was");
}

#[test]
fn a_helper_stands_under_its_manager_only_in_the_managers_own_section() {
    let kept = |section: Option<&str>| Kept { section: section.map(str::to_string), ..Kept::default() };
    let manager = |section: Option<&str>| Row { look: Look::Working, agents: 1, kept: kept(section), ..shell(0, None, Idle::Nothing) };
    let helper = |section: Option<&str>| Row {
        look: Look::Working,
        agents: 1,
        kept: kept(section),
        parent: Some(Parent { tab: 0, pane: 7 }),
        started_by: Some("lead".to_string()),
        ..shell(1, None, Idle::Nothing)
    };
    let nests = |rows: &[Row]| -> Vec<Vec<Nest>> {
        let list = nested(rows, in_section_order(sections(rows, false, &[]), &names(&["Review"]), true), |_| None);
        list[0].groups.iter().map(|group| (0..group.rows.len()).map(|place| nest_of(group, place).clone()).collect()).collect()
    };
    let together = nests(&[manager(Some("Review")), helper(Some("Review"))]);
    assert_eq!(together.len(), 1, "one section holds both");
    assert!(matches!(together[0][0], Nest::Head(_)) && together[0][1] == Nest::Kid { last: true }, "in one section they are a family: {together:?}");
    let apart = nests(&[manager(Some("Review")), helper(None)]);
    assert_eq!(apart.len(), 2, "two groups");
    assert!(apart.iter().all(|group| group == &[Nest::Alone]), "in two groups they stand apart, each alone: {apart:?}");
}

// Mended to the new fact (b3800, his A1072e): a row of another computer was in no section at all (its tab has no number here that a section of this list could name); it keeps the section that its own
// window put it in (`as_far`), and the list in front groups it by that under the computer's heading, as it groups its own rows. It still never joins a section of this list.
#[test]
fn the_rows_of_another_computer_are_in_the_sections_of_their_own_computer_and_never_in_those_of_this_one() {
    let far = as_far(Row { machine: Some("build-box".to_string()), ..tab(1, "far one", None, Some("Review")) });
    let rows = [tab(0, "near", None, Some("Review")), far];
    let list = in_section_order(sections(&rows, false, &["build-box".to_string()]), &names(&["Review"]), true);
    assert_eq!(list[0].machine, None);
    let own: Vec<(&str, usize)> = list[0].groups.iter().map(|group| (group.name.as_str(), group.rows.len())).collect();
    assert_eq!(own, [("Review", 1)], "this Mac's section holds the tab of this Mac");
    assert_eq!(list[1].machine.as_deref(), Some("build-box"));
    assert_eq!(list[1].groups.len(), 1);
    assert_eq!(list[1].groups[0].section.as_deref(), Some("Review"), "the other computer's tab is in the section that its own window put it in");
    assert_eq!(list[1].groups[0].rows, [1], "under its own computer's heading, and not with the tab of this Mac");
}
