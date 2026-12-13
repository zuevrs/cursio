//! The room that a window wider than the column of a page leaves at each side of it (`calm::side_room`): the body of the page and every strip that stands outside its scroller take this one number, so
//! that they stand in the one column of the rows.

use super::*;

#[test]
fn a_page_no_wider_than_its_column_and_margins_leaves_no_room_and_a_wider_one_leaves_half_of_the_rest_at_each_side() {
    let margins = 2.0 * controls::XL;
    // The page is as wide as the column and its two margins, or narrower: nothing is left over.
    assert_eq!(calm::side_room(calm::PAGE_MOST + margins, false), 0.0);
    assert_eq!(calm::side_room(calm::PAGE_MOST, false), 0.0);
    assert_eq!(calm::side_room(0.0, false), 0.0);
    // What is left over is shared by the two sides, so that the column stands in the middle.
    assert_eq!(calm::side_room(calm::PAGE_MOST + margins + 100.0, false), 50.0);
    // A point that cannot be shared is left out: the room is a whole number, so that nothing is drawn between two pixels.
    assert_eq!(calm::side_room(calm::PAGE_MOST + margins + 101.0, false), 50.0);
    // The sheet of Customize has a card of its own, and its page takes none of it however wide it is.
    assert_eq!(calm::side_room(calm::PAGE_MOST + margins + 400.0, true), 0.0);
}

#[test]
fn the_room_that_chips_wrap_in_is_the_column_of_the_rows_that_the_side_room_leaves() {
    // A window with the list of pages beside it, and one narrow enough that the pages are a strip over it: the page is what the window gives it, and the rows stand in what is left of it once the room at
    // both sides is taken off, which is never more than the column of a page.
    for (across, narrow) in [(500.0_f32, true), (560.0, true), (759.0, true), (760.0, false), (860.0, false), (1000.0, false), (1055.0, false), (1440.0, false)] {
        let page = if narrow { across - 2.0 * MARGIN } else { across - SIDEBAR - 3.0 * MARGIN };
        let room = page_room(across, narrow);
        let column = page - 2.0 * controls::XL - 2.0 * calm::side_room(page, false);
        assert!((room - column).abs() <= 1.0, "{across} points, narrow {narrow}: the chips wrap in {room} and the rows stand in {column}");
        assert!(room <= calm::PAGE_MOST, "{across} points: the column is never wider than a page's own");
    }
}
