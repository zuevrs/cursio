//! How the line under a result tells the checks that do not count (`stale_split`, `stale_parts`, `outdated_claim`): a check is said to be older than the files only where files are what it is older than, and a
//! check that is tied to none (the task only read, so it has no Worktree) is told apart and never as older. These read which piece is which and how many there are; they pin no wording.

use super::*;

#[test]
fn a_file_git_has_not_counted_is_not_called_binary() {
    let unknown = uncounted(FileForm::Unread);
    assert!(unknown.is_some());
    assert_ne!(unknown, uncounted(FileForm::Binary));
    assert_ne!(uncounted(FileForm::Text), uncounted(FileForm::Binary));
}

#[test]
fn a_check_that_is_tied_to_no_files_is_counted_apart_from_the_ones_that_are_older_than_them() {
    let older = [Currency::AfterEdit, Currency::OtherRevision { was: "abc".into() }, Currency::Changed];
    assert_eq!(stale_split(3, &older), (3, 0), "an edit after it, another commit and other files each make a check older than the files");
    assert_eq!(stale_split(1, &[Currency::Unplaced]), (0, 1), "a check of a task with no Worktree is tied to none, and is older than nothing");
    let mixed = [Currency::Unplaced, Currency::AfterEdit, Currency::Superseded, Currency::Current];
    assert_eq!(stale_split(2, &mixed), (1, 1), "one of each kind; a check that a later one replaced and one that counts are no part of the stale");
}

#[test]
fn the_split_makes_no_more_checks_than_the_tally_counted_and_a_check_the_details_hold_no_row_for_is_older() {
    assert_eq!(stale_split(1, &[Currency::Unplaced, Currency::Unplaced]), (0, 1), "the tally is what was counted: the line says no more checks than it has");
    assert_eq!(stale_split(0, &[Currency::Unplaced]), (0, 0), "nothing that does not count, nothing to split");
    assert_eq!(stale_split(2, &[Currency::Unplaced]), (1, 1), "a check that the details hold no row for is older, as every one of them was said before");
    let none: [Currency; 0] = [];
    assert_eq!(stale_split(2, &none), (2, 0));
}

#[test]
fn each_kind_of_check_that_does_not_count_has_a_piece_of_its_own_and_none_has_none() {
    assert!(stale_parts(0, 0).is_empty(), "no check that does not count, no piece");
    let (older, unplaced) = (stale_parts(1, 0), stale_parts(0, 1));
    assert_eq!((older.len(), unplaced.len()), (1, 1));
    assert_ne!(older, unplaced, "a check that is tied to none is not told as one that is older than the files");
    assert_eq!(stale_parts(1, 1), [older[0].clone(), unplaced[0].clone()], "both kinds stand in the line, the older first");
    assert_ne!(stale_parts(2, 0), older, "the piece of the older checks counts the older checks");
    assert_ne!(stale_parts(0, 2), unplaced, "and the piece of the checks that are tied to none counts those");
}

#[test]
fn a_report_that_says_the_checks_passed_is_answered_by_older_only_where_a_check_is_older() {
    assert_ne!(outdated_claim(0), outdated_claim(1), "where no check is older than the files the line does not say that they are");
    assert_eq!(outdated_claim(1), outdated_claim(4), "where one is, it is the one claim that they are older, however many");
}

#[test]
fn older_checks_warn_and_unplaced_checks_stay_neutral() {
    let parts = stale_parts(1, 1);
    assert_eq!(parts[0].say, Say::Warn);
    assert_eq!(parts[1].say, Say::Quiet);
}
