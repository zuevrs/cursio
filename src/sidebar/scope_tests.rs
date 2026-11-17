//! The list that has a scope (`build_vertical_list_project_chip`, his A983a): `sections_in` lists the tabs of one project, with the pinned ones and the one in front kept as the strip
//! keeps them, and says nothing else different from `sections`. No window is here; the chip, the menu and the narrowed list are `workspace/list_project_chip_tests.rs`.

use super::idle_tests::row as shell;
use super::*;
use std::path::Path;

/// A tab with a shell in it, in the project `project` (none for a tab that is in no project).
fn tab(place: u64, project: Option<&str>) -> Row {
    Row { project: project.map(PathBuf::from), ..shell(place, None, Idle::Nothing) }
}

fn listed(sections: &[Section]) -> Vec<usize> {
    sections.iter().flat_map(|section| &section.groups).flat_map(|group| &group.rows).copied().collect()
}

fn headings(sections: &[Section]) -> Vec<String> {
    sections.iter().flat_map(|section| &section.groups).filter(|group| group.headed).map(|group| group.name.clone()).collect()
}

/// Five tabs: two of alpha (the first is in front), two of beta and one of none.
fn five() -> Vec<Row> {
    let mut rows = vec![tab(0, Some("/w/alpha")), tab(1, Some("/w/beta")), tab(2, Some("/w/alpha")), tab(3, None), tab(4, Some("/w/beta"))];
    rows[0].front = true;
    rows
}

#[test]
fn with_no_scope_the_sections_are_what_they_always_were() {
    let rows = five();
    assert_eq!(sections_in(None, &rows, false, &[]), sections(&rows, false, &[]));
    assert_eq!(listed(&sections_in(None, &rows, false, &[])), [0, 2, 1, 4, 3]);
    assert_eq!(headings(&sections_in(None, &rows, false, &[])), ["alpha", "beta", OTHER]);
}

#[test]
fn a_scope_lists_the_tabs_of_its_project_and_no_heading_says_which() {
    let rows = five();
    let alpha = sections_in(Some(Path::new("/w/alpha")), &rows, false, &[]);
    assert_eq!(listed(&alpha), [0, 2]);
    assert_eq!(alpha.len(), 1, "one computer");
    assert_eq!(alpha[0].groups.len(), 1, "one group, the project's");
    assert_eq!(alpha[0].groups[0].name, "alpha");
    assert!(headings(&alpha).is_empty(), "the chip says which project it is: {:?}", headings(&alpha));
    // Another project: the front tab is of alpha, so it is kept (the window moves the scope to it in the next frame) and the two groups tell their tabs apart.
    let beta = sections_in(Some(Path::new("/w/beta")), &rows, false, &[]);
    assert_eq!(listed(&beta), [0, 1, 4], "beta's two and the tab in front");
    assert_eq!(headings(&beta), ["alpha", "beta"]);
    // With the front tab of the scope the list is the scope's alone.
    let mut rows = five();
    rows[0].front = false;
    rows[1].front = true;
    assert_eq!(listed(&sections_in(Some(Path::new("/w/beta")), &rows, false, &[])), [1, 4]);
    // A tab that is in no project is `All projects`' alone.
    assert_eq!(listed(&sections_in(Some(Path::new("/w/alpha")), &five(), false, &[])), [0, 2], "the tab of none is not in a project's list");
}

#[test]
fn a_pinned_tab_stays_and_a_list_that_keeps_one_keeps_its_two_headings() {
    let mut rows = five();
    rows[1].pinned = true;
    let got = sections_in(Some(Path::new("/w/alpha")), &rows, false, &[]);
    assert_eq!(listed(&got), [1, 0, 2], "the pinned tab of beta first, as the pinned tabs always are, then the tabs of alpha");
    assert_eq!(headings(&got), ["Pinned", "alpha"], "two groups, told apart");
}

/// The list and the strip read ONE rule: every tab the list drops is a tab `tabs::out_of_scope` says the strip leaves out, and none other.
#[test]
fn the_list_keeps_exactly_the_tabs_that_the_strip_keeps() {
    let scope = Path::new("/w/alpha");
    let mut rows = Vec::new();
    for project in [Some("/w/alpha"), Some("/w/beta"), None] {
        for pinned in [false, true] {
            for front in [false, true] {
                let mut row = tab(rows.len() as u64, project);
                (row.pinned, row.front) = (pinned, front);
                rows.push(row);
            }
        }
    }
    let kept: Vec<usize> = rows.iter().filter(|row| !crate::tabs::out_of_scope(Some(scope), row.project.as_deref(), row.pinned, row.front)).map(|row| row.place).collect();
    let mut got = listed(&sections_in(Some(scope), &rows, false, &[]));
    got.sort_unstable();
    assert_eq!(got, kept, "the same tabs");
    assert!(kept.len() < rows.len() && !kept.is_empty(), "the table has tabs of both kinds");
}

#[test]
fn the_rows_of_another_computer_are_not_narrowed_by_a_folder_of_this_one() {
    let mut rows = five();
    rows.push(Row { machine: Some("far".to_string()), ..tab(5, Some("/srv/gamma")) });
    rows.push(Row { machine: Some("far".to_string()), ..tab(6, None) });
    let got = sections_in(Some(Path::new("/w/alpha")), &rows, false, &[]);
    assert_eq!(listed(&got), [0, 2, 5, 6], "this Mac's alpha, and every row of the computer");
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].machine, None);
    assert_eq!(got[1].machine.as_deref(), Some("far"));
}

#[test]
fn the_eye_and_the_scope_both_apply() {
    let mut rows = five();
    rows[2].agents = 1;
    rows[1].agents = 1;
    // The eye on lists what goes on: alpha's second tab and beta's first; the scope keeps alpha's.
    assert_eq!(listed(&sections_in(Some(Path::new("/w/alpha")), &rows, true, &[])), [2]);
    // A list with nothing in it has no section at all, which is the list's own empty word.
    rows[2].agents = 0;
    assert!(sections_in(Some(Path::new("/w/alpha")), &rows, true, &[]).is_empty());
}
