//! The groups that a person makes in the list of sessions, as the marks file keeps them: a group with a name, the sessions in it, its order among the others, what goes when it
//! goes, and that a file from before groups, or one that another window changed, is read as it is. The window that draws them is tested with its own code (`session_mine_tests`).

use super::*;

const NOW: u64 = 1_800_000_000_000;

fn make(marks: &mut Marks, id: &str, name: &str, at: u64) {
    marks.apply_group(&GroupEdit::Make { id: id.to_string(), name: name.to_string() }, at);
}

fn names(marks: &Marks) -> Vec<&str> {
    marks.groups().iter().map(|group| group.name.as_str()).collect()
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-marks-groups-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_group_is_made_with_a_name_and_a_session_is_put_in_it_and_taken_out_again() {
    let mut marks = Marks::default();
    make(&mut marks, "g1", "  Parser \n work ", NOW);
    assert_eq!(names(&marks), ["Parser work"], "a name is one line, as a session's is");
    marks.apply("claude:a", &Edit::Group(Some("g1".into())), NOW + 1);
    assert_eq!(marks.group_of("claude:a").map(|group| group.id.as_str()), Some("g1"));
    assert_eq!(marks.group_of("claude:b"), None, "a session that was not put in it is in none");
    marks.apply("claude:a", &Edit::Group(None), NOW + 2);
    assert_eq!(marks.group_of("claude:a"), None);
    assert_eq!(marks.len(), 0, "a session left with nothing marked is not kept");
    assert_eq!(names(&marks), ["Parser work"], "the group is kept with no session in it");
}

#[test]
fn a_group_with_no_name_is_not_made_and_the_same_id_is_made_once() {
    let mut marks = Marks::default();
    make(&mut marks, "g1", "   ", NOW);
    make(&mut marks, "g2", "\n\t", NOW);
    assert!(marks.groups().is_empty(), "nothing is left of the name, so there is nothing to call it by");
    make(&mut marks, "g3", "Release", NOW);
    make(&mut marks, "g3", "Another", NOW + 1);
    assert_eq!(names(&marks), ["Release"], "a window that makes the group that another one made leaves it as it is");
    let long = "x".repeat(500);
    make(&mut marks, "g4", &long, NOW);
    assert_eq!(marks.groups()[1].name.chars().count(), NAME, "a name is cut to the length of a session's");
}

#[test]
fn a_session_is_put_only_in_a_group_that_is_there() {
    let mut marks = Marks::default();
    marks.apply("claude:a", &Edit::Group(Some("g9".into())), NOW);
    assert_eq!(marks.group_of("claude:a"), None);
    assert_eq!(marks.len(), 0, "a group that is not there is nothing to keep");
}

#[test]
fn renaming_gives_a_new_name_and_an_empty_one_leaves_the_old() {
    let mut marks = Marks::default();
    make(&mut marks, "g1", "Parser work", NOW);
    marks.apply_group(&GroupEdit::Rename { id: "g1".into(), name: " Cache   work ".into() }, NOW + 1);
    assert_eq!(names(&marks), ["Cache work"]);
    marks.apply_group(&GroupEdit::Rename { id: "g1".into(), name: "   ".into() }, NOW + 2);
    assert_eq!(names(&marks), ["Cache work"], "a name with nothing in it does not take the name away: a group has to be called something");
    marks.apply_group(&GroupEdit::Rename { id: "g7".into(), name: "Lost".into() }, NOW + 3);
    assert_eq!(names(&marks), ["Cache work"], "a group that is not there is not made by a rename");
}

#[test]
fn ungrouping_takes_every_session_out_and_keeps_what_else_was_done_to_them() {
    let mut marks = Marks::default();
    make(&mut marks, "g1", "Parser work", NOW);
    make(&mut marks, "g2", "Release", NOW + 1);
    marks.apply("claude:plain", &Edit::Group(Some("g1".into())), NOW + 2);
    marks.apply("claude:pinned", &Edit::Group(Some("g1".into())), NOW + 3);
    marks.apply("claude:pinned", &Edit::Pin(true), NOW + 4);
    marks.apply("codex:other", &Edit::Group(Some("g2".into())), NOW + 5);
    marks.apply_group(&GroupEdit::Remove { id: "g1".into() }, NOW + 6);
    assert_eq!(names(&marks), ["Release"]);
    assert!(marks.get("claude:plain").is_none(), "a session that had nothing but the group is forgotten");
    assert!(marks.pinned("claude:pinned") && marks.group_of("claude:pinned").is_none(), "its pin stays");
    assert_eq!(marks.group_of("codex:other").map(|group| group.name.as_str()), Some("Release"), "the other group is as it was");
}

#[test]
fn the_groups_stand_in_the_order_they_were_made_and_a_move_swaps_two_neighbours() {
    let mut marks = Marks::default();
    for (id, name) in [("g1", "First"), ("g2", "Second"), ("g3", "Third")] {
        make(&mut marks, id, name, NOW);
    }
    assert_eq!(names(&marks), ["First", "Second", "Third"]);
    marks.apply_group(&GroupEdit::Move { id: "g1".into(), step: 1 }, NOW + 1);
    assert_eq!(names(&marks), ["Second", "First", "Third"]);
    marks.apply_group(&GroupEdit::Move { id: "g3".into(), step: -1 }, NOW + 2);
    assert_eq!(names(&marks), ["Second", "Third", "First"]);
    // The ends have no place to go to, and a group that is not there does not move.
    marks.apply_group(&GroupEdit::Move { id: "g2".into(), step: -1 }, NOW + 3);
    marks.apply_group(&GroupEdit::Move { id: "g1".into(), step: 1 }, NOW + 4);
    marks.apply_group(&GroupEdit::Move { id: "g8".into(), step: 1 }, NOW + 5);
    assert_eq!(names(&marks), ["Second", "Third", "First"]);
}

#[test]
fn only_so_many_groups_are_made() {
    let mut marks = Marks::default();
    for at in 0..MOST_GROUPS + 5 {
        make(&mut marks, &format!("g{at}"), &format!("Group {at}"), NOW);
    }
    assert_eq!(marks.groups().len(), MOST_GROUPS);
}

#[test]
fn a_session_in_a_group_is_not_among_the_first_to_go_when_the_file_is_full() {
    let mut marks = Marks::default();
    make(&mut marks, "g1", "Parser work", NOW);
    marks.apply("claude:grouped", &Edit::Group(Some("g1".into())), 1);
    for at in 0..MOST + 10 {
        marks.apply(&format!("codex:n{at}"), &Edit::Name(Some(format!("name {at}"))), 10 + at as u64);
    }
    assert!(marks.len() <= MOST);
    assert!(marks.group_of("claude:grouped").is_some(), "the oldest change of all stays: it holds a group's member, as a pin does");
}

#[test]
fn groups_are_written_with_the_marks_and_read_back_and_a_file_from_before_them_is_read() {
    let dir = folder("file");
    let path = dir.join(FILE);
    let (written, saved) = edit_all(&path, &[GroupEdit::Make { id: "g1".into(), name: "Parser work".into() }], &[("claude:a".to_string(), Edit::Group(Some("g1".into())))], NOW);
    saved.unwrap();
    let written = written.unwrap();
    assert_eq!(names(&written), ["Parser work"]);
    let read = load(&path);
    assert_eq!(read, written, "what was written is what is read");
    assert_eq!(read.group_of("claude:a").map(|group| group.name.as_str()), Some("Parser work"));
    // A second window that changes something else makes its change on what the file says now, so the group stays.
    let (after, saved) = edit_many(&path, &[("claude:b".to_string(), Edit::Pin(true))], NOW + 1);
    saved.unwrap();
    assert_eq!(names(&after.unwrap()), ["Parser work"]);
    assert!(load(&path).group_of("claude:a").is_some());
    // A file that a build before groups wrote has marks and no groups.
    std::fs::write(&path, r#"{"marks":{"claude:z":{"pinned":true,"at":5}}}"#).unwrap();
    let old = load(&path);
    assert!(old.pinned("claude:z") && old.groups().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_with_a_group_does_not_say_anything_when_no_group_is_made() {
    let mut marks = Marks::default();
    marks.apply("claude:a", &Edit::Pin(true), NOW);
    let text = serde_json::to_string(&marks).unwrap();
    assert!(!text.contains("group"), "a file as it was before groups: {text}");
}
