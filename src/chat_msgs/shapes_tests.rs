//! The plain words of a table and of a heading at the edges of what Markdown allows: what Copy gives for them is what the window shows, and nothing else of the line that wrote them.

use super::*;

#[test]
fn a_bar_with_a_backslash_before_it_is_a_character_of_its_cell_and_not_the_end_of_it() {
    assert_eq!(plain_of("| command | meaning |\n|---|---|\n| `ls \\| wc` | count |"), "command\tmeaning\nls | wc\tcount");
    assert_eq!(plain_of("| a |\n|---|\n| x \\| y |"), "a\nx | y");
}

#[test]
fn a_row_of_dashes_that_is_data_stays_and_only_the_line_under_the_head_goes() {
    assert_eq!(plain_of("| a | b |\n|---|---|\n| - | - |\n| x | y |"), "a\tb\n-\t-\nx\ty");
    assert_eq!(plain_of("| - | - |\n|---|---|\n| x | y |"), "-\t-\nx\ty", "a head that is dashes is a head");
    assert_eq!(plain_of("Name | Age\n---|---\nBob | 5"), "Name | Age\nBob | 5", "a table with no bars at its ends loses its line of dashes too");
}

#[test]
fn the_line_under_the_head_of_a_table_that_is_quoted_goes_too() {
    assert_eq!(plain_of("> | a | b |\n> |---|---|\n> | 1 | 2 |"), "a\tb\n1\t2");
}

#[test]
fn a_heading_that_is_shut_with_hashes_loses_them_and_a_hash_stuck_to_a_word_stays() {
    assert_eq!(plain_of("## Using C#"), "Using C#");
    assert_eq!(plain_of("# F#"), "F#");
    assert_eq!(plain_of("## Using C# ##"), "Using C#");
    assert_eq!(plain_of("### Title ###\ntext"), "Title\ntext");
}
