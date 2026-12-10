//! Which rows the list drew the last time, which is what decides whether words that were picked in a message of his still have a row.

use super::*;

#[test]
fn the_row_of_an_item_is_shown_only_for_as_long_as_the_last_frame_drew_it() {
    let mut spans = Spans::default();
    spans.begin(0.0, 600.0);
    spans.note(4, 100.0, 220.0);
    spans.note(5, 220.0, 400.0);
    assert!(spans.shows(4) && spans.shows(5), "the rows that were drawn are shown");
    assert!(!spans.shows(3), "a row that was not drawn is not");
    // The list is drawn again and has scrolled on: the rows of the frame before are not what the person sees.
    spans.begin(0.0, 600.0);
    spans.note(9, 100.0, 200.0);
    assert!(spans.shows(9) && !spans.shows(4) && !spans.shows(5), "only what the last frame drew");
}
