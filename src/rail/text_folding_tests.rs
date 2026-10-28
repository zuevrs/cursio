//! How many lines a text takes in the card of the rail: a line holds about as many cells as `LETTERS_A_LINE`, and a letter of the han takes two
//! cells and a mark that goes on its letter none, so the count is of cells and not of `char`s. A text in Russian is one cell for each letter.
use super::*;

#[test]
fn the_lines_of_a_text_are_counted_in_cells_so_that_a_wide_letter_takes_what_it_takes() {
    assert_eq!(lines_of(&"\u{65e5}".repeat(23), 3), 1, "23 han are 46 cells, a line");
    assert_eq!(lines_of(&"\u{65e5}".repeat(24), 3), 2, "24 han are 48 cells");
    assert_eq!(lines_of(&format!("e{}", "\u{301}".repeat(60)), 3), 1, "marks that go on a letter take no room");
    assert_eq!(lines_of(&"\u{436}".repeat(46), 3), 1, "a Russian letter is one cell");
    assert_eq!(lines_of(&"\u{436}".repeat(47), 3), 2);
}
