//! A file that a turn deleted is made again by the undo of the turn, from the lines that were taken out of it. The file is gone, so reading it failed (`Reading x failed`) and the whole undo stopped
//! with it, with the files that were there left as they were. A hunk that is nothing but lines taken out (`takes_a_file_away`) is the file that was deleted, whole; one that has a line beside its
//! change, or puts one in, is an edit of a file that must be there, and is refused as it always was.

use super::*;

/// The hunk of a file that a turn deleted: every line of it taken out.
fn deleted(path: &str, lines: &[&str]) -> ToolHunk {
    let details: Vec<Detail> = lines.iter().map(|line| Detail::Removed(line.to_string())).collect();
    hunks_from_details(Some(path), &details).remove(0)
}

/// The hunk of an edit that turns the line `old` into `new` with a line after it that stays.
fn edit(path: &str, old: &str, new: &str) -> ToolHunk {
    hunks_from_details(Some(path), &[Detail::Removed(old.into()), Detail::Added(new.into()), Detail::Same("tail".into())]).remove(0)
}

#[test]
fn a_hunk_of_only_lines_taken_out_is_a_file_that_was_taken_away() {
    assert!(takes_a_file_away(&deleted("a.txt", &["one", "two"])));
    assert!(!takes_a_file_away(&edit("a.txt", "old", "new")));
    let beside = hunks_from_details(Some("a.txt"), &[Detail::Same("keep".into()), Detail::Removed("one".into())]).remove(0);
    assert!(!takes_a_file_away(&beside), "a line that stays beside the change is a file that is still there");
    let put_in = hunks_from_details(Some("a.txt"), &[Detail::Added("new".into())]).remove(0);
    assert!(!takes_a_file_away(&put_in));
}

#[test]
fn the_card_of_a_deleted_file_makes_the_file_again_from_the_lines_that_were_taken_out() {
    let dir = crate::testkit::scratch::fresh("deleted-card");
    let made = revert_hunk(&dir, None, &deleted("gone.txt", &["one", "two"])).expect("the file is made again");
    assert_eq!(std::fs::read_to_string(&made).unwrap(), "one\ntwo\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_undo_of_a_turn_puts_back_the_file_that_it_deleted_and_the_file_that_it_changed() {
    let dir = crate::testkit::scratch::fresh("deleted-turn");
    std::fs::write(dir.join("b.txt"), "new\ntail\n").unwrap();
    let hunks = vec![(None, deleted("a.txt", &["x", "y"])), (None, edit("b.txt", "old", "new"))];
    let (count, put_back) = revert_turn_hunks_marking(&dir, &hunks).expect("the whole turn is undone");
    assert_eq!((count, put_back), (2, vec![true, true]));
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "x\ny\n");
    assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "old\ntail\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_was_taken_away_with_its_folder_is_made_in_a_folder_that_is_made_again() {
    let dir = crate::testkit::scratch::fresh("deleted-folder");
    revert_turn_hunks_marking(&dir, &[(None, deleted("sub/inner/gone.rs", &["fn main() {}"]))]).expect("made again");
    assert_eq!(std::fs::read_to_string(dir.join("sub/inner/gone.rs")).unwrap(), "fn main() {}\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_hunks_of_one_deleted_file_come_back_as_one_file_in_the_order_of_the_turn() {
    // The turn changed the first line of a.txt, and then deleted the file: undone from the end, the file is made again as the change left it, and the change is taken off it.
    let dir = crate::testkit::scratch::fresh("deleted-twice");
    let hunks = vec![(None, edit("a.txt", "old", "new")), (None, deleted("a.txt", &["new", "tail"]))];
    revert_turn_hunks_marking(&dir, &hunks).expect("undone");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "old\ntail\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_hunk_with_lines_beside_its_change_of_a_file_that_is_not_there_is_refused_as_it_was() {
    let dir = crate::testkit::scratch::fresh("deleted-edit");
    let error = revert_hunk(&dir, None, &edit("gone.txt", "old", "new")).expect_err("an edit of a file that is gone");
    assert!(error.contains("Reading gone.txt failed"), "{error}");
    assert!(!dir.join("gone.txt").exists());
    let turn = revert_turn_hunks_marking(&dir, &[(None, deleted("a.txt", &["x"])), (None, edit("gone.txt", "old", "new"))]).expect_err("the turn is refused whole");
    assert!(turn.contains("Reading gone.txt failed"), "{turn}");
    assert!(!dir.join("a.txt").exists(), "and nothing is written when one of them cannot be: {turn}");
    // Putting the lines on again is not a way to make a file.
    let forward = apply_hunk(&dir, None, &deleted("gone.txt", &["x"]), false).expect_err("a change is put on a file that is there");
    assert!(forward.contains("Reading gone.txt failed"), "{forward}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_deleted_file_is_made_again_only_inside_the_folder() {
    let dir = crate::testkit::scratch::fresh("deleted-outside");
    let up = revert_hunk(&dir, None, &deleted("../elsewhere.txt", &["x"])).expect_err("a way out is refused");
    assert!(up.contains("outside the folder"), "{up}");
    let outside = revert_hunk(&dir, None, &deleted("/no/such/folder/gone.txt", &["x"])).expect_err("a place outside is refused");
    assert!(outside.contains("outside the folder"), "{outside}");
    assert!(!std::path::Path::new("/no/such/folder").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_deleted_file_is_not_made_where_a_link_in_the_folder_leads_out_of_it() {
    let dir = crate::testkit::scratch::fresh("deleted-link");
    let out = crate::testkit::scratch::fresh("deleted-link-out");
    std::os::unix::fs::symlink(&out, dir.join("link")).unwrap();
    let error = revert_hunk(&dir, None, &deleted("link/gone.txt", &["x"])).expect_err("the folder that the link leads to is not this one");
    assert!(error.contains("outside the folder"), "{error}");
    assert!(!out.join("gone.txt").exists());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn the_undo_that_skips_what_conflicts_makes_the_deleted_file_again_too() {
    let dir = crate::testkit::scratch::fresh("deleted-skipping");
    let written = revert_nonconflicting_turn_hunks(&dir, &[(None, deleted("a.txt", &["x", "y"])), (None, edit("gone.txt", "old", "new"))]);
    assert_eq!(written, 1, "the file that was deleted is made, and the edit of a file that is gone is left");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "x\ny\n");
    let _ = std::fs::remove_dir_all(&dir);
}
