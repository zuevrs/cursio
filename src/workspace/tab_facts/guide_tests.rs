//! Which row of the card's lists draws which piece of the hairline of the list's helpers (`guide_of`): the row that others stand under hangs it from under its mark, the others carry it on, and
//! the last of them ends it at its middle. Where the line is and how it looks is `nest_rows`'s, and no test here reads it.

use super::*;

#[test]
fn the_row_that_others_stand_under_hangs_the_line_the_others_carry_it_on_and_the_last_ends_it() {
    let kids = [false, true, true, false, true, false];
    let pieces: Vec<Option<Guide>> = (0..kids.len()).map(|at| guide_of(&kids, at)).collect();
    assert_eq!(pieces, [Some(Guide::UnderMark), Some(Guide::Through), Some(Guide::Last), Some(Guide::UnderMark), Some(Guide::Last), None]);
}

#[test]
fn rows_that_no_other_pane_began_have_no_line_and_a_place_past_the_rows_has_none() {
    assert_eq!(guide_of(&[false, false, false], 1), None);
    assert_eq!(guide_of(&[false, true], 2), None);
    assert_eq!(guide_of(&[], 0), None);
}
