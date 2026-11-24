//! The projects of the list in the order that the settings ask for (`project_order`): the groups of this computer are put in the order of a rank each project is given, with the pinned group first and what is in no project last,
//! and projects that rank alike keep the order they came in. A pure function of the sections: no window is here; what the window asks it with, and how it holds still under the pointer, is
//! `workspace/project_order_tests.rs`.

use super::idle_tests::row as shell;
use super::*;
use std::path::Path;

/// A tab with a shell in it, in the project `project` (none for a tab that is in no project), on this computer or on `machine`.
fn tab(place: u64, project: Option<&str>, machine: Option<&str>) -> Row {
    Row { project: project.map(PathBuf::from), ..shell(place, machine, Idle::Nothing) }
}

fn names(section: &Section) -> Vec<String> {
    section.groups.iter().map(|group| group.name.clone()).collect()
}

fn listed(sections: &[Section]) -> Vec<usize> {
    sections.iter().flat_map(|section| &section.groups).flat_map(|group| &group.rows).copied().collect()
}

/// The rank that the names in `first` give, the first of them the smallest; a project that is none of them has the last rank.
fn by(first: &'static [&'static str]) -> impl Fn(&Path) -> u8 {
    move |root| first.iter().position(|name| root.ends_with(*name)).map_or(u8::MAX, |at| at as u8)
}

#[test]
fn the_projects_stand_by_their_ranks_and_the_ones_that_rank_alike_keep_the_order_they_had() {
    let rows = vec![tab(0, Some("/w/alpha"), None), tab(1, Some("/w/beta"), None), tab(2, Some("/w/alpha"), None), tab(3, None, None), tab(4, Some("/w/beta"), None), tab(5, Some("/w/gamma"), None)];
    let by_hand = sections(&rows, false, &[]);
    assert_eq!(names(&by_hand[0]), ["alpha", "beta", "gamma", OTHER], "the order of the first tab");

    let ranked = project_order(by_hand.clone(), by(&["gamma", "beta"]));
    assert_eq!(names(&ranked[0]), ["gamma", "beta", "alpha", OTHER], "gamma first, then beta; alpha has no rank and comes after the ones that have one; what is in no project is last");
    assert_eq!(listed(&ranked), [5, 1, 4, 0, 2, 3], "the tabs of a project stand as they did");
    assert_eq!(project_order(by_hand.clone(), by(&[])), by_hand, "no rank at all is the order by hand");
    // Two that rank alike keep the order of their first tab.
    let alike = project_order(by_hand.clone(), |root| u8::from(!root.ends_with("gamma")));
    assert_eq!(names(&alike[0]), ["gamma", "alpha", "beta", OTHER], "gamma ranks before the two that rank alike, which stand as they did");
    assert_eq!(alike[0].groups.iter().map(|group| group.rows.len()).sum::<usize>(), rows.len(), "nothing is added or dropped");
}

#[test]
fn the_pinned_group_stays_first_and_the_projects_of_another_computer_are_left_as_they_were() {
    let mut rows = vec![
        tab(0, Some("/w/alpha"), None),
        tab(1, Some("/w/beta"), None),
        tab(2, Some("/w/gamma"), None),
        tab(3, Some("/w/zeta"), Some("far")),
        tab(4, Some("/w/gamma"), Some("far")),
    ];
    rows[1].pinned = true;
    let by_hand = sections(&rows, false, &[]);
    let ranked = project_order(by_hand.clone(), by(&["gamma", "alpha"]));
    let own = ranked.iter().find(|section| section.machine.is_none()).expect("this computer's section");
    assert!(own.groups[0].pinned, "the pinned group stays first: {:?}", names(own));
    assert_eq!(names(own)[1..], ["gamma", "alpha"], "the projects stand by their ranks under it");
    let far = ranked.iter().find(|section| section.machine.as_deref() == Some("far")).expect("the other computer's section");
    let was = by_hand.iter().find(|section| section.machine.as_deref() == Some("far")).expect("the other computer's section");
    assert_eq!(names(far), ["zeta", "gamma"], "the other computer's projects stand as they did: a rank is made of this computer's folders");
    assert_eq!(far, was);
}
