//! What `branch_changes` says besides the files (b123, the second point): how many lines the branch put in and took out against its
//! merge-base (what git counts for the files it knows, and the lines of the plain files it does not know yet), how many files there were
//! past the end of the list, and that what a server from before these fields says is still read. A throwaway repository, as the tests of
//! `gitops` use; nothing here reaches a network.

use super::tests::Place;
use super::*;
use serde_json::json;
use std::fs;
use std::path::PathBuf;

/// A repository with `main` holding `keep.txt` (four lines) and a branch `feature` cut from it.
fn branch(place: &Place) -> PathBuf {
    let repo = place.repo("r");
    place.write(&repo, "keep.txt", "one\ntwo\nthree\nfour\n");
    place.save(&repo, "base on main");
    place.git(&repo, &["checkout", "-q", "-b", "feature"]);
    repo
}

fn paths(changes: &BranchChanges) -> Vec<&str> {
    changes.files.iter().map(|file| file.path.as_str()).collect()
}

#[test]
fn the_lines_of_the_branch_are_counted_against_its_merge_base_with_those_of_a_new_file_and_not_those_the_base_gained_since() {
    let Some(place) = Place::new("branchcounts") else { return };
    let repo = branch(&place);
    // Committed on the branch: three lines in a new file, one line of `keep.txt` for another (one put in, one taken out), and a file that is
    // not text, which git counts as `-` and has no lines to say.
    place.write(&repo, "new.txt", "a\nb\nc\n");
    place.write(&repo, "keep.txt", "one\nTWO\nthree\nfour\n");
    fs::write(repo.join("logo.bin"), [0u8, 1, 2, 3]).unwrap();
    place.save(&repo, "feature work");
    // The base moves on, and those ten lines are not the branch's.
    place.git(&repo, &["checkout", "-q", "main"]);
    place.write(&repo, "main_only.txt", &"m\n".repeat(10));
    place.save(&repo, "main moves");
    place.git(&repo, &["checkout", "-q", "feature"]);
    // A file that git does not know yet: two lines.
    place.write(&repo, "loose.txt", "x\ny\n");

    let changes = branch_changes(&repo).unwrap();

    assert_eq!(changes.base, "main");
    assert_eq!(paths(&changes), ["keep.txt", "logo.bin", "loose.txt", "new.txt"]);
    assert_eq!(changes.more, 0, "the list is whole");
    assert_eq!(changes.counts, Some(diff::Count { added: 3 + 1 + 2, removed: 1, binary: false }), "{changes:?}");
}

#[test]
fn files_past_the_end_of_the_list_are_counted_in_more_and_the_lines_are_still_those_of_every_file_git_knows() {
    let Some(place) = Place::new("branchmore") else { return };
    let repo = branch(&place);
    for name in ["a.txt", "b.txt", "c.txt"] {
        place.write(&repo, name, "one\ntwo\n");
    }
    place.save(&repo, "three files");

    // The list ends at two files: the third is counted past it, and git's count is of all three.
    let cut = branch_changes_within(&repo, 2).unwrap();
    assert_eq!(paths(&cut), ["a.txt", "b.txt"]);
    assert_eq!(cut.more, 1);
    assert_eq!(cut.counts, Some(diff::Count { added: 6, removed: 0, binary: false }));

    // A file that git does not know yet and that is past the end is a file whose lines are not read: the pair is not told.
    place.write(&repo, "loose.txt", "x\n");
    let left_out = branch_changes_within(&repo, 3).unwrap();
    assert_eq!(paths(&left_out), ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(left_out.more, 1);
    assert_eq!(left_out.counts, None, "a number that is not the whole is not told");

    // Where the list is whole, `more` is none.
    assert_eq!(branch_changes_within(&repo, 4).unwrap().more, 0);
}

#[test]
fn a_new_folder_has_no_lines_to_count_and_the_pair_is_not_told() {
    let Some(place) = Place::new("branchfolder") else { return };
    let repo = branch(&place);
    place.write(&repo, "fresh/inside.txt", "one\n");
    let changes = branch_changes(&repo).unwrap();
    assert_eq!(paths(&changes), ["fresh/"]);
    assert_eq!(changes.counts, None, "{changes:?}");
}

#[test]
fn what_a_server_from_before_the_fields_says_is_read_and_a_whole_list_says_nothing_of_them() {
    let older: BranchChanges = serde_json::from_value(json!({ "base": "main", "merge_base": "abc1234", "files": [{ "path": "a.rs" }] })).expect("the older shape is read");
    assert_eq!((older.more, older.counts), (0, None));
    assert_eq!(older.files.len(), 1);
    // And the other way round: a list that is whole, with nothing counted, is what an older reader got.
    let whole = serde_json::to_value(&older).unwrap();
    assert!(whole.get("more").is_none() && whole.get("counts").is_none(), "{whole}");
    // With the fields they come and go.
    let told = BranchChanges { more: 4, counts: Some(diff::Count { added: 7, removed: 2, binary: false }), ..older };
    let back: BranchChanges = serde_json::from_value(serde_json::to_value(&told).unwrap()).unwrap();
    assert_eq!(back, told);
}
