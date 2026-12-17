//! The rows of the rail and the sidebar: the tabs of a window, as the list groups them and the keys step along them. The sizes that a person meets
//! are 40 tabs in a busy window and 300 in the one that has not been tidied for a month.

use crate::rail::Look;
use crate::sidebar::{Row, anchor_of, sections, step, top_to_bottom};
use crate::testkit::scale::{Grown, fixed, once};
use crate::widgets::Face;
use std::path::PathBuf;

/// The tabs of a window: three tabs to a project (a tenth of them in none), a few pinned, a few of them on a computer of its own.
fn tabs(count: usize) -> Vec<Row> {
    let projects = count as u64 / 3 + 1;
    (0..count as u64)
        .map(|tab| Row {
            tab,
            place: tab as usize,
            title: format!("tab {tab}"),
            second: "Working".to_string(),
            folder: None,
            face: Face::Initials("X".to_string()),
            tint: 0x888888.into(),
            look: if tab % 3 == 0 { Look::Working } else { Look::Idle },
            agents: usize::from(tab % 3 == 0),
            held: None,
            unread: tab % 11 == 0,
            limit: false,
            machine: (tab % 17 == 0).then(|| "build-box".to_string()),
            project: (tab % 10 != 9).then(|| PathBuf::from(format!("/work/project-{}", tab % projects))),
            front: tab == 0,
            facts: Default::default(),
            pinned: tab % 25 == 0,
            started_by: None,
            parent: None,
            panes: 0,
            marks: Vec::new(),
            others: 0,
            idle: Default::default(),
            each: Vec::new(),
            colour: true,
            wash: None,
            model: None,
            kept: Default::default(),
            sleep: None,
            called: false,
        })
        .collect()
}

/// What the list gives for the tabs: the groups, the order they are drawn in, where the last tab stands, and the tab that a key steps to.
type Placed = (Vec<crate::sidebar::Section>, Vec<usize>, Option<(bool, Option<PathBuf>, Option<u64>)>, Option<usize>);

/// What the list does every time the tabs change: it groups them and puts them in the order they are drawn in; and what one key or one closed tab
/// asks of it: where the last tab stands (the row that is drawn over where a closed tab was), and the tab a key steps to from the last. Real: 300
/// tabs.
fn sections_work(count: usize) -> impl FnOnce() -> Placed {
    let rows = tabs(count);
    move || {
        let list = sections(&rows, false, &[]);
        let order = top_to_bottom(&rows, &list);
        let anchor = anchor_of(&rows, &list, rows.len() - 1);
        let next = step(&order, rows.len() - 1, 1);
        (list, order, anchor, next)
    }
}

pub(super) fn sidebar_sections() -> Grown {
    fixed("rail/sidebar_sections", 1_280).grow(sections_work)
}

#[test]
fn the_groups_hold_the_tabs_that_a_search_through_the_groups_for_each_tab_put_in_them() {
    let rows = tabs(137);
    let list = sections(&rows, false, &[]);
    let mut machines: Vec<Option<String>> = vec![None];
    for row in &rows {
        if !machines.contains(&row.machine) {
            machines.push(row.machine.clone());
        }
    }
    assert_eq!(list.len(), machines.len(), "a section for each machine that has a tab");
    for (section, machine) in list.iter().zip(&machines) {
        // The loop that the list had before a tab found its group by a key: each tab looked through the groups that there were.
        let mut groups: Vec<(bool, Option<PathBuf>, Vec<usize>)> = Vec::new();
        for (at, row) in rows.iter().enumerate() {
            if &row.machine != machine {
                continue;
            }
            match groups.iter_mut().find(|(pinned, project, _)| *pinned == row.pinned && (row.pinned || *project == row.project)) {
                Some((_, _, held)) => held.push(at),
                None => groups.push((row.pinned, if row.pinned { None } else { row.project.clone() }, vec![at])),
            }
        }
        groups.sort_by_key(|(pinned, project, _)| (!*pinned, project.is_none()));
        let made: Vec<(bool, Option<PathBuf>, Vec<usize>)> = section.groups.iter().map(|group| (group.pinned, group.project.clone(), group.rows.clone())).collect();
        assert_eq!(made, groups, "the groups of {machine:?}");
    }
}

#[test]
#[ignore = "the sizes of a real window; run it alone on a quiet machine with CURSIO_FULL_OPT=1 (the study `night_scaling_not_quadratic` says how)"]
fn the_rail_rows_at_the_sizes_of_a_person() {
    once("rail/sidebar_sections", 300, sections_work);
}
