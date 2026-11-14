//! How big the writing field at the foot of the chat is, and when the ring is drawn round it. The numbers are here so that the render and
//! the test of the layout read the same ones; nothing in this file draws.
//!
//! The field is thin, as the one in Cursor is, and it has two shapes (`Shape`). At rest, and while what is written is one line that the
//! row has room for, it is ONE ROW of 44 points: the `+` at the left, `SIDE` in from the card's edge where the words of every row of the Thread begin
//! (`PLUS_INSET`), the text after it, and at the right the chips, the voice and the send, all in the one row. When the text needs a second line, when
//! something is attached to the field, or when the row cannot give the text
//! `TEXT_LEAST` points (a narrow pane), it is the STACKED card that it was before the row: one line of text over the row of controls
//! (80 points with the 24-point line), and it grows by a line for each row that is written, to ten. It has no frame at rest: its fill
//! is its edge, and a ring of one point is put over that edge only while the keyboard has the field.
//!
//! `shape` is the ONE place that says which of the two the card is, and `card_height`, `rest_height` and `chip_under` say what that
//! costs everywhere that has to know it (the card, the band that stands in its place, the room that the ask card leaves, where the
//! menu of a chip stands under the card's top): nothing else keeps a number of the field's height.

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
/// How far in from the card's edge the BOX of the text begins (the kit's own `KIT_SIDE` is inside it) where nothing stands before it: in the one row of a
/// Thread that cannot attach (it has no `+`) it is what the bar's own room gives (`SIDE_CONTROLS`, the text being the first thing of the bar), and in the
/// stacked card it is what the box has as its own padding, so that the words of both begin `SIDE` in, which is where the words of every row of the Thread
/// begin (`user_box::TEXT_IN`). In the one row with the `+` the words follow the `+`.
pub(super) const TEXT_INSET: f32 = SIDE - KIT_SIDE;
const _: () = assert!(TEXT_INSET == SIDE_CONTROLS, "the bar's own room is the text's box's inset, or the words of the row and of the stacked card would not stand together");
/// How far in from the bar's own room the `+` of the one row stands: the card has it `SIDE` from its edge (where the words of every row begin, and where
/// the words of the stacked card begin), and the bar's room is `SIDE_CONTROLS`, so this much more. The text begins after the `+` and the gap that follows it.
pub(super) const PLUS_INSET: f32 = SIDE - SIDE_CONTROLS;

/// How high the card is when it is one row (`Shape::OneRow`): the row of controls with `SIDE_CONTROLS` over it and under it, as the stacked
/// card has them at its foot. The text is in the same row, so a line of it (`LINE`) is centred in these 44 and the card has no room of its
/// own for it.
pub(super) const ONE_ROW: f32 = 2.0 * SIDE_CONTROLS + CONTROLS;
/// The least room that the text has in the one row, the kit's own padding at its sides included: a row that cannot give it this much is not
/// a row (`shape`). It is the words of an empty field ("Ask anything") and some more, and it is what makes a pane of about 440 points the
/// narrowest that has the row with the model's chip as long as an agent's usually is.
pub(super) const TEXT_LEAST: f32 = 160.0;
/// What a line is kept short of the room by, to be said to fit it: the caret at its end, and what the layout rounds a line up by. A line
/// that is within this of the room's end is already two, so that the card is never a row with a word clipped in it.
pub(super) const FIT_SAFETY: f32 = 6.0;
/// A line of more letters than this is never said to fit: the widest room that a row can give the text (the column is 780) is not as wide
/// as this many of the narrowest letters, so the text is not set only to be told that it is long, and a paste of a book is no work.
const LONGEST_LINE: usize = 300;
/// What a width is let go over by, so that a sum of fractions that comes to the width does not tip the card out of its shape.
const EPS: f32 = 0.01;

/// What the card is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Shape {
    /// The `+` at the left, the text after it and the chips, the mic and the send at the right: all of the card is ONE row, `ONE_ROW` high.
    OneRow,
    /// The text over a row of controls (`height`): what the card was before the row, and what it still is wherever the row is not
    /// calm: more than one line, something attached, or a room too narrow for the text.
    #[default]
    Stacked,
}

/// How high a stacked card is with `rows` of text and `control_rows` rows of controls, when a row of text is `line` high; what is attached
/// above the text comes on top of that. An empty text still has its one row, the bar of controls is never less than one row, and the
/// text stops growing at `MAX_ROWS`.
pub(super) fn height(rows: usize, control_rows: usize, line: f32) -> f32 {
    TOP + rows.clamp(REST_ROWS, MAX_ROWS) as f32 * line + GAP + controls(control_rows) + BOTTOM
}

/// How high `control_rows` rows of controls are. A row is as tall as the Send button, which every control of it is, and `S1` lies between
/// rows. The bar is one row (what does not fit is behind its overflow: see `slots`) but in a pane too narrow for the model, the overflow
/// and the send together, where the model has a row of its own: that is two.
fn controls(control_rows: usize) -> f32 {
    let rows = control_rows.max(1) as f32;
    rows * CONTROLS + (rows - 1.0) * S1
}

/// What the card is, from what is in it and what the row has: `rows` is how many lines the text takes in the room of the row (`fits_one_line`
/// says whether it is one), `attached` whether anything stands in the card besides the text (a file, a quote, an offer: they have their
/// room above the text), and `room` how much the row can give the text, in points (none where the row cannot be made at all: the model, the
/// overflow and the send cannot all stand in it, or it would hide what the stacked card shows). It is the one row only where the text is no more than one line, nothing is attached,
/// and the room is `TEXT_LEAST` at least.
pub(super) fn shape(rows: usize, attached: bool, room: Option<f32>) -> Shape {
    match room {
        Some(room) if rows <= REST_ROWS && !attached && room + EPS >= TEXT_LEAST => Shape::OneRow,
        _ => Shape::Stacked,
    }
}

/// How high the card is: `ONE_ROW` when it is the row (whatever its text is, it is one line), and a stacked card's `height` otherwise.
pub(super) fn card_height(shape: Shape, rows: usize, control_rows: usize, line: f32) -> f32 {
    match shape {
        Shape::OneRow => ONE_ROW,
        Shape::Stacked => height(rows, control_rows, line),
    }
}

/// How high the card is at rest in a shape: the room that the band of an ended program keeps, and what an ask card leaves under itself.
pub(super) fn rest_height(shape: Shape) -> f32 {
    card_height(shape, REST_ROWS, 1, LINE)
}

/// How far under the top of the card the chips of the bar begin, so where a menu that stands under a chip is to stand when the card is
/// this shape: the text and the room round it in the stacked card (`TOP`, `LINE`, `GAP`), and only the padding of the row in the one row.
pub(super) fn chip_under(shape: Shape) -> f32 {
    match shape {
        Shape::OneRow => (ONE_ROW - CONTROLS) / 2.0,
        Shape::Stacked => TOP + LINE + GAP,
    }
}

/// Whether `text` is one line in a row that gives the text `room` points (its kit padding at both sides included): `measure` says how wide a
/// line of it is, in points, and is not asked of a text that has a new line in it or is longer than any room (`LONGEST_LINE`).
pub(super) fn fits_one_line(text: &str, room: f32, measure: impl FnOnce(&str) -> f32) -> bool {
    if text.contains('\n') || text.chars().take(LONGEST_LINE + 1).count() > LONGEST_LINE {
        return false;
    }
    text.is_empty() || measure(text) + FIT_SAFETY + 2.0 * KIT_SIDE <= room + EPS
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
        // The stacked card is what it was (80 and 176); the one row is the new fact that an empty field has, and it is not a copy of 80.
        assert_eq!((height(REST_ROWS, 1, LINE), height(5, 1, LINE)), (80.0, 176.0), "a stacked card of one row is 80 high and one of five rows 176");
    }

    #[test]
    fn the_ring_is_shown_only_while_the_keyboard_has_the_field() {
        assert!(ring_shown(true, true));
        assert!(!ring_shown(true, false), "a field that was clicked or opened with the focus has no ring");
        assert!(!ring_shown(false, true), "a field that does not have the keyboard shows none, whatever was typed last");
        assert!(!ring_shown(false, false));
    }

    /// The card's table (build163_thread_field_one_row): what the shape is, and what it costs, for every kind of field there is. The
    /// numbers are the owner's (`A617`, "as Cursor's"): 44 at rest and with one line, and from two lines, with a file, or in a room too
    /// narrow for the text, the card that was before the row, so that the pictures of the narrow panes and of the growing fields are what
    /// they were.
    #[test]
    fn the_card_is_one_row_of_44_at_rest_and_with_one_line_and_the_old_card_from_two_lines_or_a_file_or_a_narrow_room() {
        assert_eq!(ONE_ROW, 44.0, "the one row is the controls' 28 with 8 over and 8 under");
        let wide = Some(300.0);
        let rest = shape(REST_ROWS, false, wide);
        assert_eq!((rest, rest_height(rest)), (Shape::OneRow, 44.0), "an empty field is one row");
        assert_eq!(shape(1, false, wide), Shape::OneRow, "and so is a field with one line that fits");
        // From two lines it is the old card, by the old rule: a line more for each row, to ten.
        for (rows, old) in [(2, 104.0), (3, 128.0), (5, 176.0), (10, 296.0), (14, 296.0)] {
            let now = shape(rows, false, wide);
            assert_eq!((now, card_height(now, rows, 1, LINE)), (Shape::Stacked, old), "{rows} rows are the card that they were");
        }
        // Something attached stands over the text, and the card makes room for it as it did.
        let with_file = shape(1, true, wide);
        assert_eq!((with_file, card_height(with_file, 1, 1, LINE)), (Shape::Stacked, 80.0), "a file or a quote is over the text, so the card is stacked");
        // A room that is too short for the text, or none at all (the controls do not fit beside the text's least): the old card, as it was.
        for room in [Some(TEXT_LEAST - 1.0), Some(0.0), Some(-20.0), None] {
            let narrow = shape(1, false, room);
            assert_eq!((narrow, rest_height(narrow)), (Shape::Stacked, 80.0), "a room of {room:?} is no row");
        }
        assert_eq!(shape(1, false, Some(TEXT_LEAST)), Shape::OneRow, "a room of exactly the least is a row");
        // The one row is what it says whatever it was asked: it does not grow, for what grows is another shape.
        assert_eq!(card_height(Shape::OneRow, 7, 2, LINE), 44.0);
    }

    #[test]
    fn the_chips_of_the_bar_stand_44_under_the_top_of_a_stacked_card_and_8_under_the_top_of_the_row() {
        assert_eq!(chip_under(Shape::Stacked), 44.0, "a row of text and the room round it: 12, 24 and 8");
        assert_eq!(chip_under(Shape::OneRow), 8.0, "only the padding of the row");
        // Both are where the chip's top is, so the chip's foot and the card's own foot are as far from the top as the shape says.
        assert_eq!(chip_under(Shape::OneRow) + CONTROLS + SIDE_CONTROLS, ONE_ROW);
        assert_eq!(chip_under(Shape::Stacked) + CONTROLS + BOTTOM, rest_height(Shape::Stacked));
    }

    #[test]
    fn a_line_fits_the_row_by_its_width_less_what_is_kept_free_and_a_new_line_or_a_book_never_does() {
        let room = 200.0;
        let by = |per_char: f32| move |text: &str| text.chars().count() as f32 * per_char;
        assert!(fits_one_line("", room, |_| unreachable!("an empty field is not measured")));
        assert!(fits_one_line("hello", room, by(8.0)), "40 points of 184 (the room less the kit's padding and the safety)");
        let limit = room - 2.0 * KIT_SIDE - FIT_SAFETY;
        assert!(fits_one_line("x", room, |_| limit), "a line exactly as wide as is left fits");
        assert!(!fits_one_line("x", room, |_| limit + 0.5), "and half a point more is two lines");
        assert!(!fits_one_line("one\ntwo", room, |_| unreachable!("a new line is two lines, measured or not")));
        assert!(!fits_one_line(&"a".repeat(LONGEST_LINE + 1), room, |_| unreachable!("a line this long is not measured")));
        assert!(fits_one_line(&"i".repeat(LONGEST_LINE), 2000.0, by(1.0)), "the longest line that is measured is measured");
    }
}
