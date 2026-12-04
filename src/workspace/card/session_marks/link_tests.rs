//! The file of marks (the names, pins and archived sessions of the person), when the person keeps their dotfiles in a repository and the
//! file is a link into it: it is a link after a mark is changed, and the file that it points at has the change.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::atomic_file::kit;

#[cfg(unix)]
#[test]
fn a_link_at_the_file_of_marks_stays_a_link_and_the_file_it_points_at_has_the_mark() {
    let dir = kit::folder("marks-links");
    let path = dir.join(FILE);
    let mut before = Marks::default();
    before.apply("claude:before", &Edit::Pin(true), 1);
    let before = serde_json::to_vec_pretty(&before).unwrap();
    let mut times = 0;
    kit::links_stay_links(&path, &before, || {
        times += 1;
        let _ = edit(&path, &format!("claude:s{times}"), &Edit::Pin(true), 1_000 + times);
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_marks_that_were_written_through_a_link_are_read_back_and_the_person_alone_may_read_them() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = kit::folder("marks-links-read");
    let path = dir.join(FILE);
    let theirs = dir.join("dotfiles").join("marks.json");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&theirs, &path).unwrap();
    let (marks, saved) = edit(&path, "claude:a", &Edit::Pin(true), 5);
    saved.unwrap();
    assert!(marks.unwrap().pinned("claude:a"));
    assert!(load(&path).pinned("claude:a"), "read back by way of the link");
    assert_eq!(std::fs::read_link(&path).unwrap(), theirs);
    assert_eq!(std::fs::metadata(&theirs).unwrap().permissions().mode() & 0o777, 0o600);
    let _ = std::fs::remove_dir_all(&dir);
}
