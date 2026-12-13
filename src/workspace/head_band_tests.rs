//! The band at the top of a pane's body that its head covers (`top_room::head_band`): what hangs at the top of a body (the Find bars, the cards that a head opens, the column of notices at
//! the top) begins under it, so the head's fill is never drawn over it; and the row that a head lower in the window is for the tips of its tools. Pure facts: no window, no pane.

use super::opens_from::{OPENS_CLEAR, head_lines, head_tip_row};
use super::top_room::{HEAD_FADE, HEAD_FADE_LAP, head_band};
use crate::layout::Rect;

#[test]
fn a_head_that_keeps_its_room_or_stands_in_the_bars_row_reaches_no_way_into_the_body() {
    assert_eq!(head_band(false, 36.0), 0.0, "the body begins under a head that has a room of its own");
    assert_eq!(head_band(true, 0.0), 0.0, "a head in the bar's row is no part of the card");
    assert_eq!(head_band(false, 0.0), 0.0);
}

#[test]
fn a_head_that_lies_over_the_first_rows_reaches_past_its_fill_and_the_fade_under_it() {
    for head in [24.0, 36.0, 52.0] {
        let band = head_band(true, head);
        assert!(band >= head, "the band is never shorter than the head: {band} for a head of {head}");
        // The head's fill is solid for `head - HEAD_FADE_LAP` and fades out over `HEAD_FADE` more (`head_scrim` in `pane_view`): what begins at the band is not under any of it.
        assert!(band >= head - HEAD_FADE_LAP + HEAD_FADE, "{band} is under the fade of a head of {head}");
    }
}

#[test]
fn the_tips_of_the_tools_of_a_head_lower_in_the_window_begin_under_the_tools_and_not_at_their_sides() {
    // A card of the second row of a window: its head is a row across the card, and a tool in it is held by the row wherever along the head it stands.
    let card = Rect::new(400.0, 380.0, 500.0, 300.0);
    let row = head_tip_row(card);
    let middle = (row.top + row.bottom) / 2.0;
    assert!(row.below, "the panes lie under a head");
    for across in [row.from + 10.0, (row.from + row.to) / 2.0, row.to - 10.0] {
        assert!(row.holds(across, middle), "a tool at {across} of the head is in its row");
    }
    assert!(!row.holds(row.from - 4.0, middle), "a tool of the card at the left is not in this head's row");
    assert!(!row.holds(row.to + 4.0, middle), "nor one of the card at the right");
    assert!(!row.holds(row.from + 40.0, row.bottom), "what is under the head is not in its row");
    // The tip begins clear of the tools' own box, which stands on the middle of the head's band, as a menu of the head does (in design points, where no scale rounds).
    let (top, bottom, line) = head_lines(card);
    let clear = line - ((top + bottom) / 2.0 + crate::design::rhythm::PLATE_DISC / 2.0);
    assert!(clear >= OPENS_CLEAR - 0.001, "the tip begins {clear} under the tools");
    assert!(top >= card.y && bottom <= card.bottom(), "the head's band is inside its card");
}
