//! What a card of the Board says of a folder whose changes were counted from a list that was cut at the most that is kept (b52): `3,000+
//! files` wherever it says a number of files, and the words of a folder that was counted whole as they always were.

use super::board::{Cached, Counted, Inputs, delta_of};
use super::*;

/// The card, in the tray of what is to be looked over, of a folder in a repository whose changes were counted as `counted`.
fn glance(counted: Counted) -> Glance {
    let cached = Cached { counted: Some(counted), task: false, pr: None };
    Glance::of(
        Column::ReviewReady,
        &Inputs { repo: true, branch: None, cached: &cached, asked: None, doing: None, last: None, look: None, note: None, can_stop: false, stop: None },
    )
}

/// Changes of `files` files that have no lines to count (binary ones), so that what a card says of them is their number.
fn counted(files: usize) -> Counted {
    Counted { files, ..Counted::default() }
}

#[test]
fn a_card_whose_folder_was_counted_from_a_cut_list_says_at_least_how_many_files_and_a_whole_one_says_what_it_always_did() {
    // 3,000 are the most that are kept: a list as long as that was cut, and the card says that there are at least that many in its
    // sentence, in the count at its foot and in the line that a script reads.
    let cut = glance(counted(3000));
    assert_eq!(cut.said, "3,000+ files to look over");
    assert_eq!(card_counts(None, Column::ReviewReady, cut.delta).as_deref(), Some("3,000+ files"));
    assert_eq!(cut.describe(Column::ReviewReady).split(" | ").nth(2), Some("3,000+ files"));
    // Whole: a short list is told as it always was, in the same three places.
    let whole = glance(counted(40));
    assert_eq!(whole.said, "40 files to look over");
    assert_eq!(card_counts(None, Column::ReviewReady, whole.delta).as_deref(), Some("40 files"));
    assert_eq!(whole.describe(Column::ReviewReady).split(" | ").nth(2), Some("40 files"));
    let one = glance(counted(1));
    assert_eq!(one.said, "1 file to look over");
    assert_eq!(card_counts(None, Column::ReviewReady, one.delta).as_deref(), Some("1 file"));
}

/// b205: a count of a whole list that is a thousand or more has its thousands told apart on the Board as it has in the Changes panel and the
/// Branch view, in every place a card says one: the sentence, the count at the foot (the folder's files, its lines, and the card's own agent's
/// lines and files). The count of a card said `1234 files` and `+12345 -1007` where the panel says `1,234`.
#[test]
fn a_card_that_counts_a_whole_list_of_a_thousand_or_more_tells_the_thousands_of_every_number_apart() {
    // Files that have no lines to count.
    let whole = glance(counted(1234));
    assert_eq!(whole.said, "1,234 files to look over");
    assert_eq!(card_counts(None, Column::ReviewReady, whole.delta).as_deref(), Some("1,234 files"));
    assert_eq!(card_counts(None, Column::ReviewReady, Delta::Files(999)).as_deref(), Some("999 files"), "under a thousand nothing is told apart");
    assert_eq!(card_counts(None, Column::ReviewReady, Delta::Files(2999)).as_deref(), Some("2,999 files"), "one short of the most that are kept is whole");
    // The folder's lines.
    let folder = Delta::Lines(crate::diff::Count { added: 12_345, removed: 1_007, binary: false });
    assert_eq!(card_counts(None, Column::ReviewReady, folder).as_deref(), Some("+12,345 -1,007"));
    // What the card's own agent counted: its lines, and the files they are in.
    let own = Counts { steps: 8, added: 12_345, removed: 1_007, files: 1_432 };
    assert_eq!(own.lines().as_deref(), Some("+12,345 -1,007"));
    assert_eq!(card_counts(Some(own), Column::ReviewReady, Delta::Unknown).as_deref(), Some("+12,345 -1,007 \u{b7} 1,432 files"));
}

#[test]
fn the_facts_of_a_card_take_a_cut_list_for_a_least_and_what_has_lines_for_lines_and_the_facts_of_the_tab_for_whole() {
    assert_eq!(delta_of(None, Some(&counted(3000))), Delta::FilesCut(3000));
    assert_eq!(delta_of(Some(5), Some(&counted(2999))), Delta::Files(2999), "one short of the most that are kept is whole");
    assert_eq!(delta_of(Some(5), Some(&counted(40))), Delta::Files(40));
    // Lines are told as lines, as they were whether the list was cut or not: the number of files is not what they say.
    let with_lines = Counted { files: 3000, lines: crate::diff::Count { added: 12, removed: 0, binary: false } };
    assert_eq!(delta_of(None, Some(&with_lines)), Delta::Lines(with_lines.lines));
    // What the facts of the tab say of its folder is a whole count of it and is told as one.
    assert_eq!(delta_of(Some(3000), None), Delta::Files(3000));
    // And a card says the number that a person can check, in the singular where it is one and whole.
    assert_eq!(card_counts(None, Column::ReviewReady, Delta::FilesCut(3000)).as_deref(), Some("3,000+ files"));
    assert_eq!(card_counts(None, Column::IdleDone, Delta::FilesCut(3000)), None, "a card that is not to be looked over says no number of the folder's");
}
