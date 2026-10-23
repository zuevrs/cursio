//! How big the writing field at the foot of the chat is, and when the ring is drawn round it. The numbers are here so that the render and
//! the test of the layout read the same ones; nothing in this file draws.
//!
//! The field is thin, as the one in Cursor is: nothing is reserved above what is written, so an empty one is a single line of text over
//! the row of controls (80 points with the 24-point line), and it grows by a line for each row that is written, to ten. It has no frame
//! at rest: its fill is its edge, and a ring of one point is put over that edge only while the keyboard has the field.

use super::S1;

/// How many rows of text the field has when nothing is written, and the most that it grows to; past that the text scrolls inside.
pub(super) const REST_ROWS: usize = 1;
pub(super) const MAX_ROWS: usize = 10;
/// A row of the text: the line of the prose as GPUI draws it. GPUI draws a line at a whole number of points, so the field says the whole
/// number itself (24 for the prose's 15 at 1.6; it was 22 for 14 at 1.6, whose 22.4 is drawn as 22) so that the card is as tall as its rows
/// are (the field's text is the Thread's size, `PROSE`, and its line the prose's: what is written is set as it will be read). It was 19
/// when the prose was 13 at 1.5 (19.5, which would have been drawn as 20); the card was kept inside Cursor's numbers of that time, and it is
/// the same card at Cursor's glass ones.
pub(super) const LINE: f32 = super::PROSE_LINE_DRAWN;
/// The room above the text, between the text and the controls, and under the controls.
pub(super) const TOP: f32 = 12.0;
pub(super) const GAP: f32 = 8.0;
pub(super) const BOTTOM: f32 = 8.0;
/// A row of controls: the Send button, which is the tallest of them.
pub(super) const CONTROLS: f32 = 28.0;
/// The room at the sides of the card: the text and the files stand 12 from its edge, the controls 8 (their own padding makes up the rest).
pub(super) const SIDE: f32 = 12.0;
pub(super) const SIDE_CONTROLS: f32 = 8.0;
/// What the kit leaves at each side of its smallest textarea, which is the only size with nothing above and below the text: taken from
/// `SIDE`, so that the text still stands where `SIDE` says.
pub(super) const KIT_SIDE: f32 = 4.0;

/// How high `control_rows` rows of controls are. A row is as tall as the Send button, which every control of it is, and `S1` lies between
/// rows. The bar is one row (what does not fit is behind its overflow: see `slots`) but in a pane too narrow for the model, the overflow
/// and the send together, where the model has a row of its own: that is two.
fn controls(control_rows: usize) -> f32 {
    let rows = control_rows.max(1) as f32;
    rows * CONTROLS + (rows - 1.0) * S1
}

/// How high the card is with `rows` of text and `control_rows` rows of controls, when a row of text is `line` high; what is attached
/// above the text comes on top of that. An empty text still has its one row, the bar of controls is never less than one row, and the
/// text stops growing at `MAX_ROWS`.
pub(super) fn height(rows: usize, control_rows: usize, line: f32) -> f32 {
    TOP + rows.clamp(REST_ROWS, MAX_ROWS) as f32 * line + GAP + controls(control_rows) + BOTTOM
}

/// Whether the ring is drawn: only when the field has the keyboard and the keyboard is what was used last. It is GPUI's `focus_visible`
/// rule, worked out by hand, because the style can only be given to the element that tracks the focus handle, and that is the kit's own.
/// A field that opened with the focus, or that was clicked, is a field that is being pointed at and wants no ring.
pub(super) fn ring_shown(focused: bool, keyboard: bool) -> bool {
    focused && keyboard
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::{PROSE, PROSE_LINE};

    #[test]
    fn an_empty_field_is_a_row_of_text_over_a_row_of_controls() {
        assert_eq!(height(REST_ROWS, 1, 19.5), 75.5);
        assert_eq!(height(0, 1, 19.5), 75.5, "a field with nothing in it still has its one row");
    }

    #[test]
    fn the_field_grows_by_a_line_for_each_row_and_stops_at_ten() {
        assert_eq!(height(5, 1, 19.5), 153.5);
        assert_eq!(height(10, 1, 19.5), 251.0);
        assert_eq!(height(MAX_ROWS + 1, 1, 19.5), 251.0, "past ten rows the text scrolls and the card does not grow");
        assert_eq!(height(400, 1, 19.5), 251.0);
    }

    #[test]
    fn a_bar_with_a_second_row_adds_a_row_and_the_room_between_and_never_takes_one_away() {
        assert_eq!(height(1, 2, 19.5), 75.5 + CONTROLS + S1, "the second row is a Send button's height and the gap");
        assert_eq!(height(1, 3, 19.5), 75.5 + 64.0, "three rows: three Send buttons and two gaps");
        assert_eq!(height(1, 5, 19.5), 75.5 + 128.0, "five rows: five Send buttons and four gaps");
        assert_eq!(height(1, 0, 19.5), 75.5, "a bar has one row at least, whatever was counted");
    }

    #[test]
    fn the_line_is_a_whole_number_of_points_and_keeps_the_card_inside_the_numbers_of_cursor() {
        assert_eq!(LINE.fract(), 0.0, "GPUI rounds a line to whole points, so a fraction would be drawn as another number");
        // Mended to the new type (build14_thread_type, then build15_thread_type_b): the card was held to 76.5 and 154.5, the numbers of Cursor's
        // 19.5 line. The line is Cursor's glass 24 now (the prose: 15 at 1.6), so the card is held to what that line would make, unrounded,
        // and the rounding to whole points may only make it smaller.
        let cursor_line = PROSE * PROSE_LINE;
        assert!(height(REST_ROWS, 1, LINE) <= height(REST_ROWS, 1, cursor_line), "an empty card is {} high", height(REST_ROWS, 1, LINE));
        assert!(height(5, 1, LINE) <= height(5, 1, cursor_line), "a card of five rows is {} high", height(5, 1, LINE));
        assert_eq!(LINE, 24.0, "the line of 15 points at 1.6 is 24, and is drawn as 24");
        assert_eq!((height(REST_ROWS, 1, LINE), height(5, 1, LINE)), (80.0, 176.0), "an empty card is 80 high and one of five rows 176 (it was 78 and 166)");
    }

    #[test]
    fn the_ring_is_shown_only_while_the_keyboard_has_the_field() {
        assert!(ring_shown(true, true));
        assert!(!ring_shown(true, false), "a field that was clicked or opened with the focus has no ring");
        assert!(!ring_shown(false, true), "a field that does not have the keyboard shows none, whatever was typed last");
        assert!(!ring_shown(false, false));
    }
}
