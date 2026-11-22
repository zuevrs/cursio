//! The place of the words in a line of a file is found one letter for one as the other places of the program find it (`fold::letter`): a sigma that ends a word is the sigma of
//! the middle in a line of capitals, so that the letters that are marked and the part of a long line that a row shows are the words and not the start of the line.

use super::*;
use crate::testkit::scratch;
use std::fs;

/// `ΟΔΟΣ` and `οδος`, the road in capitals and in small letters: the last letter of the small word is the sigma that ends a word, which has no capital of its own.
const ROAD_CAPITALS: &str = "\u{39f}\u{394}\u{39f}\u{3a3}";
const ROAD_SMALL: &str = "\u{3bf}\u{3b4}\u{3bf}\u{3c2}";

#[test]
fn a_sigma_that_ends_a_word_is_the_sigma_of_the_middle_in_a_line_of_capitals() {
    // `ς` has no capital: the words typed small end in it, and a line of capitals made small one letter for one has the sigma of the middle (`fold::letter`).
    assert_eq!(marks(ROAD_SMALL, &format!("x {ROAD_CAPITALS} y")), [2, 3, 4, 5]);
    assert_eq!(marks(ROAD_CAPITALS, ROAD_SMALL), [0, 1, 2, 3], "the capitals typed find the small word, as they did");
    // A sigma in the middle of a word and the one at its end, in capitals (`ΣΙΣΥΦΟΣ`) and small (`σισυφος`).
    let upper = "\u{3a3}\u{399}\u{3a3}\u{3a5}\u{3a6}\u{39f}\u{3a3}";
    let lower = "\u{3c3}\u{3b9}\u{3c3}\u{3c5}\u{3c6}\u{3bf}\u{3c2}";
    assert_eq!(marks(lower, upper), [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(marks(upper, lower), [0, 1, 2, 3, 4, 5, 6]);
}

#[test]
fn a_line_of_capitals_that_ends_a_word_in_sigma_is_shown_around_the_words_that_were_found_in_it() {
    // The line is long, the words stand far from its start, and the sigma of the capitals is not the one that the words end in: the place of the words has to be
    // found all the same, or the row shows the start of the line, which has none of them.
    let line = format!("{} {ROAD_CAPITALS} and more\n", "x".repeat(300));
    let root = scratch::fresh("text-find-sigma");
    fs::write(root.join("a.txt"), line).unwrap();
    let found = find(&root, ROAD_SMALL, &|| false);
    assert_eq!(found.files.len(), 1, "{found:?}");
    let told = &found.files[0].lines[0].text;
    assert!(told.contains(ROAD_CAPITALS), "the row is cut around the words and not at the start of the line: {told:?}");
}
