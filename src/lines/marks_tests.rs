//! A cell holds a letter and the marks laid on it, and a line is read one character for each cell: a letter and a mark that make one letter are that letter (`ls` prints the name of a file that
//! came out of a zip made on a Mac with `й` as `и` and a breve), and marks that make no letter leave the letter as it was.

use super::testing::{feed, terminal};
use super::*;

fn read(text: &str) -> Logical {
    let mut term = terminal(12, 3);
    feed(&mut term, text);
    let mut logical = Logical::default();
    read_line(&term, Line(0), &mut logical);
    logical
}

/// A letter with its marks apart, and the one letter that they make: a breve and a diaeresis on a Russian letter, an accent, and a ring and an accent together.
const MADE: [(&str, char); 5] = [
    ("\u{438}\u{306}", '\u{439}'),
    ("\u{418}\u{306}", '\u{419}'),
    ("\u{435}\u{308}", '\u{451}'),
    ("e\u{301}", '\u{e9}'),
    ("a\u{30a}\u{301}", '\u{1fb}'),
];

#[test]
fn a_letter_and_the_marks_that_make_it_another_letter_are_that_letter_and_take_one_cell() {
    for (parts, whole) in MADE {
        let logical = read(&format!("x{parts}y"));
        assert_eq!(logical.chars()[..3], ['x', whole, 'y'], "{parts:?}");
        assert_eq!((logical.glyphs[1].first.column, logical.glyphs[2].first.column), (Column(1), Column(2)), "{parts:?}: the marks take no cell of their own");
        assert_eq!(logical.glyphs.len(), 12, "{parts:?}: one character for each cell, as before");
    }
}

#[test]
fn marks_that_make_no_letter_leave_the_letter_of_the_cell_as_it_was() {
    // An accent that no letter takes, an emoji with its selector, and a wide emoji that a joiner follows.
    for (text, first) in [("x\u{301}y", 'x'), ("\u{2764}\u{fe0f}y", '\u{2764}'), ("\u{1f469}\u{200d}y", '\u{1f469}')] {
        let logical = read(text);
        assert_eq!(logical.chars()[..2], [first, 'y'], "{text:?}");
    }
}
