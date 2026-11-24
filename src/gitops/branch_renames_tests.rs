//! A file that the branch renamed is one row in the Branch view, with the name it had and the name it has, as it is on the commit's page (b3973): the list, the lines that are counted
//! for it and its diff all look for renames, and the diff of the file is the move and the lines that changed in it, not a new file next to a deleted one. A throwaway repository, as the
//! tests of `gitops` use; nothing here reaches a network.

use super::tests::Place;
use super::*;

#[test]
fn a_file_that_the_branch_renamed_is_one_row_with_both_names_and_one_diff_that_is_the_move() {
    let Some(place) = Place::new("branchrename") else { return };
    let repo = place.repo("r");
    place.write(&repo, "old.txt", "one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\n");
    place.save(&repo, "base on main");
    place.git(&repo, &["checkout", "-q", "-b", "feature"]);
    // Moved, and one of its lines changed: the lines of the two files are the same but for that one.
    place.git(&repo, &["mv", "old.txt", "new.txt"]);
    place.write(&repo, "new.txt", "one\ntwo\nthree\nfour\nfive\nsix\nseven\nEIGHT\n");
    place.save(&repo, "move it and change a line");

    let changes = branch_changes(&repo).unwrap();

    let rows: Vec<(&str, Option<&str>, Option<Kind>)> = changes.files.iter().map(|file| (file.path.as_str(), file.from.as_deref(), file.worktree)).collect();
    assert_eq!(rows, [("new.txt", Some("old.txt"), Some(Kind::Renamed))], "one row, with the name it had and the name it has: {changes:?}");
    assert_eq!(changes.counts, Some(diff::Count { added: 1, removed: 1, binary: false }), "the line that changed, once: {changes:?}");
    // The diff that the row opens (it is asked for by the name the file has) says the move, with both names, and the line that changed in it.
    let patch = diff_text(&repo, "new.txt", Scope::BranchBase).unwrap();
    assert!(patch.contains("rename from old.txt") && patch.contains("rename to new.txt"), "the diff is a move: {patch}");
    assert!(patch.contains("-eight") && patch.contains("+EIGHT") && !patch.contains("+one"), "and the line that changed in it, not the whole file as new: {patch}");
}
