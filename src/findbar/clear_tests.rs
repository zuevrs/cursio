//! The rows that the find bar of a terminal covers at the top of its pane (`covered_rows`): its own, and the rows of the band above it where a head lies over the first rows, so that a match
//! is never revealed in a row that the head or the bar stands over.

use super::*;

#[test]
fn a_bar_that_begins_under_a_head_covers_the_rows_of_the_band_as_well() {
    assert_eq!(covered_rows(0.0, 16.0), COVERED, "no head over the rows: the bar's own");
    assert_eq!(covered_rows(32.0, 16.0), COVERED + 2, "a band of whole rows is not rounded up");
    assert_eq!(covered_rows(44.0, 16.0), COVERED + 3, "a row that the band only reaches into is covered too");
    assert!(covered_rows(44.0, 0.0) > COVERED, "a pane that has not been measured yet still covers the band");
    assert_eq!(covered_rows(-8.0, 16.0), COVERED, "a band is never less than nothing");
}
