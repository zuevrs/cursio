//! A file that was put in the index and then taken out of the folder (`AD`) keeps its staged copy when the project is staged: `git add -A` takes it for a deleted file that no
//! commit has, and drops it from the index, so the only copy of what was added is gone and the status says nothing of it. A throwaway repository, as the tests of `gitops` use;
//! nothing here reaches a network.

use super::tests::Place;
use super::{Kind, added_then_deleted_in, leave_out, stage, stage_all, status};
use std::fs;
use std::path::Path;

/// How git says a file stands: in the index against the last commit, and in the folder against the index.
fn standing(repo: &Path, path: &str) -> Option<(Option<Kind>, Option<Kind>)> {
    status(repo).unwrap().files.iter().find(|file| file.path == path).map(|file| (file.index, file.worktree))
}

/// A repository with one commit, and two files that were added and then deleted (one in a folder), and a file that has changed and one that is new.
fn with_gone_files(place: &Place) -> std::path::PathBuf {
    let repo = place.repo("r");
    place.write(&repo, "base.txt", "base\n");
    place.save(&repo, "base");
    place.write(&repo, "gone.txt", "only copy\n");
    place.write(&repo, "dir/gone too.txt", "second copy\n");
    place.git(&repo, &["add", "gone.txt", "dir/gone too.txt"]);
    fs::remove_file(repo.join("gone.txt")).unwrap();
    fs::remove_file(repo.join("dir/gone too.txt")).unwrap();
    place.write(&repo, "base.txt", "changed\n");
    place.write(&repo, "new.txt", "new\n");
    repo
}

const ADDED_THEN_DELETED: Option<(Option<Kind>, Option<Kind>)> = Some((Some(Kind::Added), Some(Kind::Deleted)));

#[test]
fn staging_named_files_keeps_the_staged_copy_of_one_that_was_added_and_then_deleted() {
    let Some(place) = Place::new("ad_stage_named") else { return };
    let repo = with_gone_files(&place);
    assert_eq!(standing(&repo, "gone.txt"), ADDED_THEN_DELETED, "the setup is what the test says it is");
    let paths: Vec<String> = ["base.txt", "gone.txt", "dir/"].iter().map(|path| path.to_string()).collect();
    stage(&repo, &paths).unwrap();
    assert_eq!(standing(&repo, "base.txt"), Some((Some(Kind::Modified), None)), "what could be staged was");
    assert_eq!(standing(&repo, "gone.txt"), ADDED_THEN_DELETED, "the file named is still in the index");
    assert_eq!(standing(&repo, "dir/gone too.txt"), ADDED_THEN_DELETED, "so is the one that a folder named");
    assert_eq!(place.git(&repo, &["show", ":gone.txt"]), "only copy", "with what was added");
    assert_eq!(place.git(&repo, &["show", ":dir/gone too.txt"]), "second copy");
    assert!(standing(&repo, "new.txt").is_some_and(|(index, _)| index.is_none()), "a file that was not named is left alone");
}

#[test]
fn staging_everything_keeps_the_staged_copy_of_one_that_was_added_and_then_deleted() {
    let Some(place) = Place::new("ad_stage_all") else { return };
    let repo = with_gone_files(&place);
    stage_all(&repo).unwrap();
    assert_eq!(standing(&repo, "base.txt"), Some((Some(Kind::Modified), None)));
    assert_eq!(standing(&repo, "new.txt"), Some((Some(Kind::Added), None)), "everything else is staged");
    assert_eq!(standing(&repo, "gone.txt"), ADDED_THEN_DELETED);
    assert_eq!(standing(&repo, "dir/gone too.txt"), ADDED_THEN_DELETED);
    assert_eq!(place.git(&repo, &["show", ":gone.txt"]), "only copy");
    // And it is the same the second time: nothing is left to stage but the file is still there.
    stage_all(&repo).unwrap();
    assert_eq!(place.git(&repo, &["show", ":dir/gone too.txt"]), "second copy");
}

#[test]
fn a_file_that_was_deleted_after_the_last_commit_is_still_staged_as_a_deletion() {
    let Some(place) = Place::new("ad_stage_plain_delete") else { return };
    let repo = place.repo("r");
    place.write(&repo, "kept.txt", "k\n");
    place.write(&repo, "removed.txt", "r\n");
    place.save(&repo, "base");
    fs::remove_file(repo.join("removed.txt")).unwrap();
    stage_all(&repo).unwrap();
    assert_eq!(standing(&repo, "removed.txt"), Some((Some(Kind::Deleted), None)), "only a file that no commit has is kept");
}

#[test]
fn a_file_that_was_added_and_then_deleted_before_the_first_commit_is_kept_as_well() {
    let Some(place) = Place::new("ad_stage_unborn") else { return };
    let repo = place.repo("r");
    place.write(&repo, "only.txt", "o\n");
    place.git(&repo, &["add", "only.txt"]);
    fs::remove_file(repo.join("only.txt")).unwrap();
    place.write(&repo, "other.txt", "x\n");
    stage_all(&repo).unwrap();
    assert_eq!(standing(&repo, "only.txt"), ADDED_THEN_DELETED);
    assert_eq!(standing(&repo, "other.txt"), Some((Some(Kind::Added), None)));
}

#[test]
fn the_files_that_were_added_and_then_deleted_are_read_from_what_git_says_of_the_status() {
    let said = [
        "1 AD N... 000000 100644 000000 0000 aaaa with space.txt",
        "1 .M N... 100644 100644 100644 bbbb cccc modified.txt",
        "2 R. N... 100644 100644 100644 dddd eeee R100 1 AD N... not.txt",
        "1 AD N... a name that is the rename's from-path",
        "1 AD N... 000000 100644 000000 0000 ffff -dash.txt",
        "u UU N... 100644 100644 100644 100644 1 2 3 conflict.txt",
        "",
    ]
    .join("\0");
    assert_eq!(added_then_deleted_in(said.as_bytes()), ["with space.txt", "-dash.txt"], "a rename's from-path is no entry, and a name that begins with a dash is kept as it is");
    assert!(added_then_deleted_in(b"").is_empty());
    assert_eq!(leave_out(&["a b/c.txt".to_string()]), [":(exclude,top,literal)a b/c.txt"], "from the top of the project, and as a name and not a pattern");
}
