//! The three items under a table (`Expand`, `Copy as cells`, the sign that copies it) are not drawn under the table that is the end of what is being said (`pack_thread_no_flicker_measured_1203`): they
//! stand at the end of the row, where the row grows, and rode down by the height of each row of the table that came and up again as the row eased into its place.

use crate::chat_ui::code_blocks::ends_the_words;

#[test]
fn a_table_is_the_end_of_the_words_when_only_space_comes_after_it() {
    // "| a |\n|---|\n| 1 |" is 17 bytes long: the table ends there.
    assert!(ends_the_words("| a |\n|---|\n| 1 |", Some(17)));
    assert!(ends_the_words("| a |\n|---|\n| 1 |\n\n  \n", Some(17)), "space after it is nothing");
    assert!(!ends_the_words("| a |\n|---|\n| 1 |\n\nAfter it.", Some(17)), "words after it make it a table in the middle");
    assert!(ends_the_words("| a |\n|---|\n| 1 |\n| 2 | tw", Some(17)), "the row that is being written goes on from the last whole one: it is the table's");
    assert!(!ends_the_words("| a |\n|---|\n| 1 |\n\n```rust\nfn", Some(17)), "a block after a blank line is not");
    assert!(ends_the_words("words", None), "a table that does not say where it ends is held back too");
    assert!(ends_the_words("words", Some(99)), "a place past the end is the end");
}

#[test]
fn rows_that_the_stream_has_not_finished_are_the_end_of_the_table_however_many_come_in_one_piece() {
    // A piece of the stream may bring the end of one row and the beginning of the next, or several rows and the beginning of one: all of them go on from the last whole row.
    assert!(ends_the_words("| a |\n|---|\n| 1 |\n| 2 |\n| 3 | th", Some(17)), "two rows after the last whole one");
    assert!(ends_the_words("| a |\n|---|\n| 1 |\n  | 2 |\n| 3 |\n|", Some(17)), "rows that are indented, and a pipe by itself");
    assert!(ends_the_words("| a |\n|---|\n| 1 |  \n| 2 |", Some(17)), "space at the end of the last whole row");
    assert!(!ends_the_words("| a |\n|---|\n| 1 |\n| 2 |\n\nWords", Some(17)), "words after a blank line, with rows before the blank line");
    assert!(!ends_the_words("| a |\n|---|\n| 1 |\n| 2 |\nWords", Some(17)), "a line that is no row, with a row before it");
    assert!(!ends_the_words("| a |\n|---|\n| 1 |\n\n| b |\n|---|", Some(17)), "a second table after a blank line is a block after the first");
}
