//! Starting a repository in a folder that has none (b3402): `.git` is made there and nothing else is written, the person's own `init.defaultBranch` names the branch, and a folder that
//! is not there is the error that every call says for it.

use super::tests::Place;
use super::*;
use std::fs;
use std::path::PathBuf;

/// A folder of the test's own with one file of a person's in it.
fn plain(place: &Place, name: &str) -> PathBuf {
    let path = place.dir.join(name);
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("notes.txt"), "mine\n").unwrap();
    path
}

/// What the folder holds, by name.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_folder_with_no_git_is_given_a_repository_and_nothing_else_is_written() {
    let Some(place) = Place::new("init-new") else { return };
    let folder = plain(&place, "plain");
    assert_eq!(status(&folder), Err(Error::NotARepo), "the folder is no repository before");
    assert_eq!(init(&folder), Ok(()));
    assert_eq!(names(&folder), [".git", "notes.txt"], "git's own folder is the one thing that came");
    assert_eq!(fs::read_to_string(folder.join("notes.txt")).unwrap(), "mine\n", "the person's file is as it was");
    // The branch is the one that the person's own configuration names, and nothing is committed: the file is a new one.
    assert_eq!(place.git(&folder, &["symbolic-ref", "--short", "HEAD"]), "main");
    assert_ne!(place.raw(&folder, &["rev-parse", "--verify", "-q", "HEAD"]).status.code(), Some(0), "no commit was made");
    let said = status(&folder).expect("what has changed can be asked now");
    assert_eq!(said.files.len(), 1, "{said:?}");
    assert!(said.files[0].untracked && said.files[0].path == "notes.txt", "{said:?}");
}

#[test]
fn a_folder_that_is_a_repository_already_is_left_as_it_is() {
    let Some(place) = Place::new("init-again") else { return };
    let folder = plain(&place, "again");
    assert_eq!(init(&folder), Ok(()));
    place.git(&folder, &["add", "notes.txt"]);
    place.git(&folder, &["commit", "-q", "-m", "first"]);
    let before = place.git(&folder, &["rev-parse", "HEAD"]);
    assert_eq!(init(&folder), Ok(()), "git reinitializes it and says nothing is the matter");
    assert_eq!(place.git(&folder, &["rev-parse", "HEAD"]), before, "the history is where it was");
    assert_eq!(place.git(&folder, &["status", "--porcelain"]), "", "and nothing is changed");
}

#[test]
fn a_folder_that_is_not_there_and_a_file_are_the_error_that_every_call_says() {
    let Some(place) = Place::new("init-gone") else { return };
    assert_eq!(init(&place.dir.join("gone")), Err(Error::NotARepo));
    let file = place.dir.join("a-file");
    fs::write(&file, "x").unwrap();
    assert_eq!(init(&file), Err(Error::NotARepo), "a file is no folder to start one in");
    assert!(!place.dir.join("gone").exists(), "a folder that was not there is not made");
}
