//! Files that git holds in a way that a row of the Changes list does not show: a new file that the index has by its name only (`git add -N`, which tools use so that a new
//! file shows in `git diff`). The calls of the window must do with such a file what they do with any new one.

use super::tests::Place;
use super::*;
use std::fs;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_new_file_that_git_has_by_name_only_is_deleted_by_discard_and_never_left_empty() {
    let Some(place) = Place::new("discard-intent-to-add") else { return };
    let repo = place.repo("r");
    place.write(&repo, "a.txt", "a\n");
    place.write(&repo, "gone/keep.txt", "kept\n");
    place.save(&repo, "base");
    place.write(&repo, "a.txt", "a edited\n");
    place.write(&repo, "new.txt", "work that is in no commit\n");
    place.write(&repo, "gone/only.txt", "the only file of a new folder\n");
    place.write(&repo, "other.txt", "another new file, not named by the call\n");
    place.write(&repo, "plain.txt", "a new file that git has not met\n");
    place.git(&repo, &["add", "-N", "new.txt", "gone/only.txt"]);

    let seen = status(&repo).unwrap();
    let row = seen.files.iter().find(|file| file.path == "new.txt").expect("the file is listed");
    assert_eq!((row.index, row.worktree, row.untracked), (None, Some(Kind::Added), false), "this is the row that git writes as `.A`: {row:?}");

    // One call with every kind: a changed file, one that git has by name only (in a folder of its own too), and one that git has not met.
    discard(&repo, &names(&["a.txt", "new.txt", "gone/only.txt", "plain.txt"]), true).unwrap();

    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "a\n", "a changed file is as the index has it");
    assert!(!repo.join("new.txt").exists(), "a new file that is discarded is gone, and not left as an empty file");
    assert!(!repo.join("gone/only.txt").exists(), "the same in a folder");
    assert!(repo.join("gone/keep.txt").exists(), "and what the folder had before is as it was");
    assert!(!repo.join("plain.txt").exists(), "a file that git has not met is gone");
    assert!(repo.join("other.txt").exists(), "what the call did not name is as it was");
    let left = status(&repo).unwrap();
    let listed: Vec<&str> = left.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(listed, ["other.txt"], "nothing that was discarded is still listed");
    assert!(place.git(&repo, &["ls-files", "--", "new.txt", "gone/only.txt"]).trim().is_empty(), "and the index does not name them any more");
}

#[test]
fn a_new_file_that_git_has_by_name_only_and_was_edited_since_is_deleted_too() {
    let Some(place) = Place::new("discard-intent-to-add-edited") else { return };
    let repo = place.repo("r");
    place.write(&repo, "a.txt", "a\n");
    place.save(&repo, "base");
    place.write(&repo, "-dash.txt", "first\n");
    place.git(&repo, &["add", "-N", "--", "./-dash.txt"]);
    place.write(&repo, "-dash.txt", "first\nsecond\n");

    let seen = status(&repo).unwrap();
    let row = seen.files.iter().find(|file| file.path == "-dash.txt").expect("the file is listed");
    discard(&repo, &row.here(), true).unwrap();

    assert!(!repo.join("-dash.txt").exists(), "a name that begins with a dash goes as any other");
    assert!(status(&repo).unwrap().files.is_empty());
}
