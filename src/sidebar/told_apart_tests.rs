//! Two projects that are called alike have headings that are not the same words: each says where its project is after its name. A heading that no other has the name of, the pinned group and what is in
//! no project are left as they are.

use super::idle_tests::row as shell;
use super::*;
use crate::projects::with_place;
use std::path::Path;

fn tab(tab: u64, project: Option<&str>) -> Row {
    Row { project: project.map(PathBuf::from), ..shell(tab, None, Idle::Nothing) }
}

/// The place of a folder as the system joins the folders of a path: `/a` is `/a` on a Unix and `\a` on a Windows (`projects::apart` joins a tail with what the system puts between folders).
fn place(text: &str) -> Option<String> {
    Some(text.replace('/', std::path::MAIN_SEPARATOR_STR))
}

/// The headings of this computer's groups, from the top, as the window names them with `home` as its home folder.
fn headings(rows: &[Row], home: Option<&str>) -> Vec<String> {
    let mut list = sections(rows, false, &[]);
    told_apart(&mut list, home.map(Path::new));
    list[0].groups.iter().map(|group| group.name.clone()).collect()
}

#[test]
fn two_projects_of_one_name_have_headings_that_say_where_each_is() {
    let rows = [
        tab(0, Some("/Users/me/Projects/cursio-dev/cursio")),
        tab(1, Some("/Users/me/Projects/cursio")),
        tab(2, Some("/Users/me/Projects/docs")),
    ];
    assert_eq!(headings(&rows, Some("/Users/me")), [with_place("cursio", Some("cursio-dev")), with_place("cursio", Some("Projects")), "docs".to_string()]);
}

#[test]
fn the_tabs_of_one_project_are_one_heading_and_a_project_that_is_alone_by_its_name_keeps_it() {
    let rows = [tab(0, Some("/work/api")), tab(1, Some("/work/web")), tab(2, Some("/work/api"))];
    assert_eq!(headings(&rows, None), ["api", "web"]);
}

#[test]
fn the_pinned_group_and_the_tabs_of_no_project_are_not_projects_to_tell_from_one_called_alike() {
    let pinned = Row { pinned: true, ..tab(0, Some("/a/api")) };
    let rows = [pinned, tab(1, None), tab(2, Some("/a/api")), tab(3, Some("/b/api"))];
    let names = headings(&rows, None);
    assert_eq!(names[0], tr!(PINNED).to_string(), "the pinned group keeps its name");
    assert!(names.contains(&tr!(OTHER).to_string()), "so do the tabs of no project: {names:?}");
    assert!(names.contains(&with_place("api", place("/a").as_deref())) && names.contains(&with_place("api", place("/b").as_deref())), "{names:?}");
}

#[test]
fn each_computer_is_told_apart_among_its_own_projects_only() {
    let over_there = |tab_of, project| Row { machine: Some("studio".to_string()), ..tab(tab_of, Some(project)) };
    let rows = [tab(0, Some("/a/api")), over_there(1, "/x/api"), over_there(2, "/y/api")];
    let mut list = sections(&rows, false, &[]);
    told_apart(&mut list, None);
    let names: Vec<Vec<&str>> = list.iter().map(|section| section.groups.iter().map(|group| group.name.as_str()).collect()).collect();
    let (x, y) = (with_place("api", place("/x").as_deref()), with_place("api", place("/y").as_deref()));
    assert_eq!(names, [vec!["api"], vec![x.as_str(), y.as_str()]], "a project is called as another only where its own computer has it");
}
