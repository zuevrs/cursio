//! A project's folder that is gone, or is no folder, is told so by the verbs that list it (`files`, `services`), and is not told as a project with nothing
//! in it: an agent that asks after a pane whose Worktree was archived must not read "nothing here" as a project that is empty.

use super::*;
use crate::testkit::scratch;

#[test]
fn a_folder_that_is_gone_or_is_no_folder_cannot_be_read_and_one_with_nothing_in_it_can() {
    let base = scratch::fresh("project-folder-gone");
    let empty = base.join("empty");
    std::fs::create_dir(&empty).unwrap();
    assert!(readable(&empty).is_ok(), "a folder with nothing in it is a folder: it is listed, and the list is empty");
    let file = base.join("a-file.txt");
    std::fs::write(&file, "not a folder").unwrap();
    assert!(readable(&file).is_err(), "a file is no folder of a project");
    std::fs::remove_dir(&empty).unwrap();
    assert_eq!(
        readable(&empty).unwrap_err(),
        "the project's folder cannot be read: it is not there",
        "the words that `inside` has for the same folder, so that a listing and a read tell it alike"
    );
    assert_eq!(inside(&empty, "x.txt").unwrap_err(), readable(&empty).unwrap_err());
}
