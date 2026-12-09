//! A file or a folder called `HEAD` at the top of a project. Git reads a bare `HEAD` as a name that is a revision and a path both, and refuses the calls that take it before a `--`
//! (`fatal: ambiguous argument 'HEAD': both revision and filename`). Another agent mended a call of its own that failed so; these are the calls of the window that ask git for HEAD:
//! the counts of the changes, the diff of a whole change, the undo of the last commit and the look at a switch that stopped halfway.

use super::tests::Place;
use super::*;
use std::fs;
use std::path::PathBuf;

/// A project on `main` with two commits and a file called `HEAD` at its top (it is in both), and `a.txt` changed by one line after them.
fn project(place: &Place, name: &str) -> PathBuf {
    let repo = place.repo(name);
    fs::write(repo.join("HEAD"), "a file, and no name of git's\n").unwrap();
    fs::write(repo.join("a.txt"), "one\n").unwrap();
    place.git(&repo, &["add", "-A"]);
    place.git(&repo, &["commit", "-q", "-m", "first"]);
    fs::write(repo.join("a.txt"), "one\ntwo\n").unwrap();
    place.git(&repo, &["add", "-A"]);
    place.git(&repo, &["commit", "-q", "-m", "second"]);
    fs::write(repo.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    repo
}

#[test]
fn the_lines_that_changed_are_counted_where_a_file_is_called_head() {
    let Some(place) = Place::new("head-file-counts") else { return };
    let repo = project(&place, "p");
    let counts = crate::disk::numstat(&repo).expect("git is asked for the counts and does not refuse the name HEAD");
    assert_eq!(counts.get("a.txt").map(|count| (count.added, count.removed)), Some((1, 0)), "{counts:?}");
}

#[test]
fn the_whole_change_since_the_last_commit_is_diffed_where_a_file_is_called_head() {
    let Some(place) = Place::new("head-file-diff") else { return };
    let repo = project(&place, "p");
    for path in [None, Some("a.txt")] {
        let said = diff_in(&repo, path, Scope::Head, 3).unwrap_or_else(|error| panic!("{path:?}: {error:?}"));
        assert!(said.contains("+three"), "{path:?}: {said}");
    }
}

#[test]
fn the_last_commit_is_taken_back_where_a_file_is_called_head() {
    let Some(place) = Place::new("head-file-undo") else { return };
    let repo = project(&place, "p");
    let undone = undo_last_commit(&repo).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(undone.message.trim(), "second");
    assert_eq!(place.git(&repo, &["rev-list", "--count", "HEAD", "--"]), "1", "the branch is back on the first commit");
}

#[test]
fn a_project_with_no_commit_and_a_file_called_head_has_nothing_to_go_back_to() {
    let Some(place) = Place::new("head-file-nothing") else { return };
    let repo = place.repo("p");
    fs::write(repo.join("HEAD"), "a file, and no name of git's\n").unwrap();
    assert!(matches!(undo_last_commit(&repo), Err(Error::NothingToUndo)), "no commit is no earlier commit, and not a failure of git");
}

#[test]
fn a_switch_that_stopped_halfway_is_told_where_a_file_is_called_head() {
    let Some(place) = Place::new("head-file-halfway") else { return };
    let repo = place.repo("p");
    fs::write(repo.join("HEAD"), "a file, and no name of git's\n").unwrap();
    fs::write(repo.join("a.txt"), "main\n").unwrap();
    place.git(&repo, &["add", "-A"]);
    place.git(&repo, &["commit", "-q", "-m", "main"]);
    place.git(&repo, &["switch", "-q", "-c", "other"]);
    fs::write(repo.join("a.txt"), "other\n").unwrap();
    place.git(&repo, &["add", "-A"]);
    place.git(&repo, &["commit", "-q", "-m", "other"]);
    place.git(&repo, &["switch", "-q", "main"]);
    assert_eq!(halfway(&repo, "main", "other"), Ok(None), "a folder that nothing was done to is whole");
    // What a checkout leaves when a hook stops it at the move of HEAD: the index and the files are the other branch's, HEAD is where it was.
    place.git(&repo, &["read-tree", "-m", "-u", "refs/heads/main", "other"]);
    assert_eq!(halfway(&repo, "main", "other"), Ok(Some("other".to_string())), "the files of the other branch under the old one are a switch that stopped");
}
