//! The table of the panel at the right (the comment over `HEAD_EDGE` in `card.rs`; design65, his A949j) held as numbers, so that a later change
//! of the panel is checked against what the study found and not against what the code happened to say: one test for each row of the table
//! that has a number, in the order of the table. A pin here that a deliberate change breaks is mended to the new fact and says so over the line.

use crate::scale::{Density, Row};

/// The row of the table `row`: a line of the tree and a changed file are one height, 26 and 24 compact, between the 22 of the explorer that
/// Cursor carries and the 28 of the tree of its Glass.
#[test]
fn a_line_of_the_files_and_a_changed_file_are_26_points_and_24_compact() {
    for row in [Row::File, Row::Change] {
        assert_eq!(Density::Comfortable.row_height(row), 26.0, "{row:?}");
        assert_eq!(Density::Compact.row_height(row), 24.0, "{row:?}: the least that is still a hit area");
    }
}
