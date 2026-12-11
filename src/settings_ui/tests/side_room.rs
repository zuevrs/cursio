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
