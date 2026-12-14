//! The heads of the groups of the Sessions where two projects, or two folders, are called alike: each says where its folder is after its name, a head that no other has the name of is left as it is, and
//! what a group is kept under (its id: a fold, an order) is the folder's, whatever the head says.

use super::*;
use std::time::Duration;

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

/// A session of an agent in the project (and folder) `root`, called `name`; the lower `at` is the newer.
fn row_in(at: usize, root: &str, name: &str) -> Row {
    let place = Where { folder: root.to_string(), folder_name: name.to_string(), project: root.to_string(), project_name: name.to_string(), env: Env::Main };
    Row { at, updated: Some(now() - Duration::from_secs(10 * (at as u64 + 1))), agent: "Codex".to_string(), phase: Phase::Earlier, place, mine: None }
}

/// `(id, head)` of each group of the way, in the order they stand, told apart with `home` as the home folder.
fn heads(by: GroupBy, rows: &[Row], home: Option<&str>) -> Vec<(String, String)> {
    let view = View { by, ..View::default() };
    let mut made = layout(&Input { pinned: &[], rest: rows, most: 12, view: &view, now: now(), offset: 0, mine: &[], narrowed: false });
    told_apart(by, &mut made.sections, home.map(Path::new));
    made.sections.iter().map(|section| (section.id.clone(), section.label.clone())).collect()
}

#[test]
fn two_projects_of_one_name_have_heads_that_say_where_each_is_and_keep_the_id_of_their_folder() {
    let rows = [row_in(0, "/Users/me/Projects/cursio-dev/cursio", "cursio"), row_in(1, "/Users/me/Projects/cursio", "cursio"), row_in(2, "/Users/me/Projects/docs", "docs")];
    assert_eq!(
        heads(GroupBy::Project, &rows, Some("/Users/me")),
        [
            ("project:/Users/me/Projects/cursio-dev/cursio".to_string(), projects::with_place("cursio", Some("cursio-dev"))),
            ("project:/Users/me/Projects/cursio".to_string(), projects::with_place("cursio", Some("Projects"))),
            ("project:/Users/me/Projects/docs".to_string(), "docs".to_string()),
        ]
    );
}

#[test]
fn two_folders_of_one_name_are_told_apart_in_the_way_that_groups_by_folder_and_the_other_ways_are_left() {
    let rows = [row_in(0, "/w/a/api", "api"), row_in(1, "/w/b/api", "api")];
    let by_folder: Vec<String> = heads(GroupBy::Folder, &rows, None).into_iter().map(|(_, head)| head).collect();
    assert_eq!(by_folder, [projects::with_place("api", Some("a")), projects::with_place("api", Some("b"))]);
    let by_agent: Vec<String> = heads(GroupBy::Agent, &rows, None).into_iter().map(|(_, head)| head).collect();
    assert_eq!(by_agent, ["Codex"], "the agent's head is the agent's: no folder is its place");
}

#[test]
fn the_pinned_group_and_the_groups_of_the_person_are_nobodys_projects_to_tell_apart() {
    let rows = [row_in(0, "/a/api", "api"), row_in(1, "/b/api", "api")];
    let view = View { by: GroupBy::Project, ..View::default() };
    let mine = [Mine { id: "m1".to_string(), name: "api".to_string() }];
    let pinned = [row_in(2, "/c/api", "api")];
    let mut made = layout(&Input { pinned: &pinned, rest: &rows, most: 12, view: &view, now: now(), offset: 0, mine: &mine, narrowed: false });
    told_apart(GroupBy::Project, &mut made.sections, None);
    let heads: Vec<&str> = made.sections.iter().map(|section| section.label.as_str()).collect();
    assert_eq!(heads[..2], [tr!("Pinned"), "api"], "the pinned group and the group of the person's own keep their names");
    assert_eq!(heads[2..], [projects::with_place("api", place("/a").as_deref()), projects::with_place("api", place("/b").as_deref())], "the two projects are told apart");
}

/// A place as the system joins its folders: the head says it with the separator of the system, which is a backslash on a PC and a slash on a Mac.
fn place(text: &str) -> Option<String> {
    Some(text.replace('/', std::path::MAIN_SEPARATOR_STR))
}
