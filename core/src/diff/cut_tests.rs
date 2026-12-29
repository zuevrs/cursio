//! A change that was read in part knows it: the text of it ended inside the last hunk, which has fewer lines than its head says. The head of a card then says how many of
//! the changed lines it shows, of how many the list of changes counted for the file.

use super::*;

/// What git writes for a file of `lines` lines that were put in, and of that text the first `kept` lines (the rest is what a read that stops at its most does not give).
fn put_in(lines: usize, kept: usize) -> String {
    let mut text = format!("diff --git a/big.log b/big.log\nindex 1..2 100644\n--- a/big.log\n+++ b/big.log\n@@ -0,0 +1,{lines} @@\n");
    for number in 1..=kept {
        text.push_str(&format!("+line {number}\n"));
    }
    text
}

#[test]
fn a_text_that_ends_inside_its_last_hunk_is_a_cut_change_and_one_that_is_read_to_its_end_is_not() {
    assert!(!parse(&put_in(40, 40)).is_cut());
    assert!(parse(&put_in(40, 39)).is_cut());
    assert!(parse(&put_in(40, 1)).is_cut());
    // Nothing of the hunk read at all: the head is there and no line is.
    assert!(parse(&put_in(40, 0)).is_cut());
    // A change with no hunk is not a cut one (nothing was read of it, or it is not text).
    assert!(!parse("Binary files a/logo.png and b/logo.png differ\n").is_cut());
    assert!(!parse("").is_cut());
}

#[test]
fn only_the_last_hunk_can_be_the_one_that_was_cut() {
    let whole = "@@ -1,2 +1,2 @@\n a\n-b\n+c\n@@ -20,3 +20,3 @@\n x\n-y\n z\n+w\n";
    assert!(!parse(whole).is_cut());
    let torn = "@@ -1,2 +1,2 @@\n a\n-b\n+c\n@@ -20,3 +20,3 @@\n x\n-y\n";
    assert!(parse(torn).is_cut());
    // A piece short of lines that is not the last was not cut by the read: what comes after it was read.
    let odd = "@@ -1,5 +1,5 @@\n a\n-b\n@@ -20,1 +20,1 @@\n-y\n+w\n";
    assert!(!parse(odd).is_cut());
}

#[test]
fn a_head_with_no_count_for_a_side_is_one_line_and_a_note_of_the_end_of_a_file_is_no_line() {
    assert!(!parse("@@ -3 +3 @@\n-a\n+b\n").is_cut());
    assert!(parse("@@ -3 +3 @@\n-a\n").is_cut());
    assert!(!parse("@@ -3 +3 @@\n-a\n\\ No newline at end of file\n+b\n\\ No newline at end of file\n").is_cut());
    // A line of context that an editor took the blank from is still a line of the piece.
    assert!(!parse("@@ -1,3 +1,3 @@\n a\n\n-c\n+d\n").is_cut());
    // A head that says nothing of lengths (a merge's) is not judged.
    assert!(!parse("@@@ -1,3 -1,3 +1,4 @@@\n  a\n").is_cut());
}

#[test]
fn a_new_file_of_which_only_the_first_lines_are_kept_is_a_cut_change() {
    let text: String = (1..=30).map(|number| format!("line {number}\n")).collect();
    assert!(all_added(&text, 10).is_cut());
    assert!(!all_added(&text, 30).is_cut());
    assert!(!all_added(&text, 500).is_cut());
}

#[test]
fn a_cut_change_says_how_many_changed_lines_it_shows_of_how_many_the_list_counted() {
    let count = |added, removed| Some(Count { added, removed, binary: false });
    let cut = parse(&put_in(395_689, 3));
    assert_eq!(cut.counts(), (3, 0));
    assert_eq!(cut.cut_at(count(395_689, 0).as_ref()), Some((3, 395_689)));
    // Lines taken out are changed lines too, on both sides of the sentence.
    let mixed = parse("@@ -1,50 +1,50 @@\n-a\n+b\n-c\n");
    assert_eq!(mixed.counts(), (1, 2));
    assert_eq!(mixed.cut_at(count(80, 20).as_ref()), Some((3, 100)));
    // No count in the list, a file that is not text, or a count that is not more than what is shown: nothing to say beside the shown number.
    assert_eq!(cut.cut_at(None), None);
    assert_eq!(cut.cut_at(Some(&Count { added: 400, removed: 0, binary: true })), None);
    assert_eq!(cut.cut_at(count(3, 0).as_ref()), None);
    assert_eq!(cut.cut_at(count(2, 0).as_ref()), None);
    // A change that is whole says nothing, whatever the list counted.
    assert_eq!(parse(&put_in(40, 40)).cut_at(count(900, 0).as_ref()), None);
}
