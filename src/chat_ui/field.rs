//! How big the writing field at the foot of the chat is, and when the ring is drawn round it. The numbers are here so that the render and
//! the test of the layout read the same ones; nothing in this file draws.
//!
//! The field is thin, as the one in Cursor is, and it has two shapes (`Shape`). At rest, and while what is written is one line that the
//! row has room for, it is ONE ROW of 40 points: the `+` at the left, `SIDE` in from the card's edge where the words of every row of the Thread begin
//! (`PLUS_INSET`), the words after it, and at the right the chip of the model with its mark and how much it thinks, the voice and the send, all in the one row (the
//! owner's A909 to A910, way C: Cursor's field). The chip of the model says less before the words do (`slots::Form`: whole, the mark and the level, the mark
//! alone), and the row is the row at every width that has room for the words' `TEXT_FLOOR`. When the text needs a second line, or something is attached to the
//! field, it is the STACKED card: the words over a row of controls, `+` at the left and the model, the voice and the send at the right (72 points with the
//! 24-point line), and it grows by a line for each row that is written, to `MAX_ROWS` (seventeen, the most that `MOST_HEIGHT` holds, and fewer in a pane that is not tall enough for
//! that: `most_rows`). It has no frame at rest: its fill is its edge, and a ring of one point is put over that edge only while the keyboard has the field.
//!
//! Nothing stands under the card at rest and nothing holds room for it: the mode, the chips of what is not usual and the ring of the context are controls of the card's own row (the
//! `slots` bar), where the Thread works is said by the head of the pane (and by the row over the field of an empty Thread), and what the Thread has to say besides is a strip of its
//! own, `FOOT_GAP` (9) under the card's lower edge, only while it has something to say.
//!
//! `shape` is the ONE place that says which of the two the card is, and `card_height`, `rest_height` and `model_under` say what that
//! costs everywhere that has to know it (the card, the band that stands in its place, the room that the ask card leaves, where the
//! menu of a chip stands under the card's top): nothing else keeps a number of the field's height.

use super::*;

// Where the list of offers stands: at the word that is completed.
pub(in crate::chat_ui) mod offers_at;
// What the field looks like while the agent works: the share of the full ink that each part of its chrome is drawn in (its fill does not change).
pub(in crate::chat_ui) mod working;
// What the card does with the rows that the kit's text area laid the words out in (`rows_planned`).
#[cfg(test)]
mod follows_kit;

/// How many rows of text the field has when nothing is written, and the most that it grows to (as many as `MOST_HEIGHT` holds); past that the text scrolls inside. A pane that is not
/// tall enough for that many has fewer (`most_rows`).
pub(super) const REST_ROWS: usize = 1;
pub(super) const MAX_ROWS: usize = (MOST_HEIGHT / LINE) as usize;
/// The form of a chip of a setting: the chips of the card's row are the control's, which runs concentric with the corner of the field that they stand 8 points in (`Form::within`: the
/// field's 20 less the 8, taken to the rung 10), a rounded square in a capsule no more.
pub(super) fn chip_form() -> Form {
    Form::Control
}
/// The room between the card's lower edge and the strip that may stand under it (a Computer whose link is down, where the Thread came from, the subscription): 9 points, the number that
/// Cursor leaves under its field before the line of its status (8 of that line's own padding at the top and 1 of the invisible border round it). The strip is there only while it has
/// something to say, and takes this room and its own height then.
pub(super) const FOOT_GAP: f32 = 9.0;

/// A row of the text: the line of the prose as GPUI draws it. GPUI draws a line at a whole number of points, so the field says the whole
/// number itself (24 for the prose's 15 at 1.6; it was 22 for 14 at 1.6, whose 22.4 is drawn as 22) so that the card is as tall as its rows
/// are (the field's text is the Thread's size, `PROSE`, and its line the prose's: what is written is set as it will be read). It was 19
/// when the prose was 13 at 1.5 (19.5, which would have been drawn as 20); the card was kept inside Cursor's numbers of that time, and it is
/// the same card at Cursor's glass ones.
pub(super) const LINE: f32 = super::PROSE_LINE_DRAWN;
/// The room above the text, between the text and the controls, and under the controls: 8 each, so the first line has as much over it as the controls have under them.
pub(super) const TOP: f32 = 8.0;
pub(super) const GAP: f32 = 8.0;
pub(super) const BOTTOM: f32 = 8.0;
/// A row of controls: the round buttons and the chips of the card are 24 across and high, Send, Stop and the microphone among them.
pub(super) const CONTROLS: f32 = 24.0;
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
/// How far in from the bar's own room the last control of the one row ends (the Send, the Stop, or the microphone that stands in Send's place): the mirror of `PLUS_INSET`, so that the two
/// round buttons, which are one size, stand one distance from the card's two edges, 12 points (his A1037g: the row stood 12.6 from its left edge and 8.6 from its right, and read as
/// uneven; the disc fills its box now, so the two are 12 and 12). The words and the chip of the model give the room. The stacked card keeps its controls `SIDE_CONTROLS` from both edges, as
/// its words stand `SIDE` in at both.
pub(super) const SEND_INSET: f32 = PLUS_INSET;

/// How high the card is when it is one row (`Shape::OneRow`): the row of controls with `SIDE_CONTROLS` over it and under it, as the stacked
/// card has them at its foot. The text is in the same row, so a line of it (`LINE`) is centred in these 40 and the card has no room of its
/// own for it.
pub(super) const ONE_ROW: f32 = 2.0 * SIDE_CONTROLS + CONTROLS;
/// The circle that is DRAWN for the `+`: the click box's own size, `CONTROLS`, which is 0.60 of the one row's height (his A964e asked for 0.61 of it; 0.61 of 40 is 24.4, which would not fit the
/// 24 that every control of the row is). The disc fills its box, so what is seen and what is pressed are one thing. It stands 12 from the card's left edge, not the 8 of the reference's own
/// row: the box of the `+` is on the axis of the words of every row of the Thread (`PLUS_INSET`, the owner's A933e), and that is not moved.
pub(super) const PLUS_CIRCLE: f32 = CONTROLS;
/// The circle that is DRAWN for Send, for Stop and for the microphone: the `+`'s own size (his A1028, the form answer `discs`: the field's round buttons were 34 and 30 pixels across in his
/// picture, and he saw the row as uneven), so the four are ONE size. It fills its click box of `CONTROLS`, so its distance from the card's right edge is the box's own: 8 points, 0.20 of
/// the height, in the stacked card; in the one row the box ends `SEND_INSET` further in, so the circle stands 12 from the right edge, where the `+`'s stands from the left one (his A1037g).
pub(super) const SEND_CIRCLE: f32 = PLUS_CIRCLE;
/// How much room the row tries to give the words, the kit's own padding at its sides included: the chip of the model says less (the mark and the level, then the mark
/// alone: `slots::one_row`) before the words have less than this. It is where Cursor's composer shortens the hint of an empty field to its short words, and it was 160 (the longest hint
/// whole): a hint that does not fit says less (`narrow::Class`), the words that are written ask for what they need (`room_for_line`), and the name of the model, which stays in the card all
/// the time, no longer gives way to the hint of an empty field.
pub(super) const TEXT_LEAST: f32 = 120.0;
/// The least room that the words keep in the row, whatever the chip says: the words of an empty field in a narrow pane ("Ask anything", about 85 points) and the kit's
/// padding. A room under this is no row (`shape`): one line of words is never put in the stacked card for want of a few points above it (a pane of 300 points has the row
/// with the model's mark alone and about 94 points of words), and it is stacked only where the words would be cut by the card's edge.
pub(super) const TEXT_FLOOR: f32 = 88.0;
/// How big the agent's mark in the model's chip is, and so how wide the chip is when it is the mark alone: `mark_chip_side` says how much room it has at each side.
pub(super) const MARK: f32 = 14.0;

/// How much room the mark has at each side in the model's chip when that is the mark alone, so that the chip is as wide as it is high.
pub(super) fn mark_chip_side(height: f32) -> f32 {
    (height - MARK) / 2.0
}

/// How far in from its edge a chip of `height` puts the first thing it shows: every chip of the card's row stands at the height of the round buttons and has `CARD_CHIP_SIDE` at its sides, and a
/// chip that is the agent's mark alone (`mark_only`) has what makes it as wide as it is high.
pub(super) fn chip_side(height: f32, mark_only: bool) -> f32 {
    if mark_only { mark_chip_side(height) } else { CARD_CHIP_SIDE }
}

/// How far the middle of the x-height of a label lies UNDER the middle of the line that GPUI sets it in, as a part of the size of the font: GPUI puts the baseline at
/// `(line - (ascent + descent)) / 2 + ascent` from the top of the line, so the middle of the x-height is `((ascent - descent) - x_height) / 2` under the middle of the
/// line, which is 0.083 of the size for the system's UI font at the sizes of the card (measured in the owner's screenshot of 2026-11-15: 1.04 points at 12.5, the labels' x-height
/// middle at 982.6 against the circles' middle at 981.0 at 1.4375 pixels to the point; `window_tests/composer_axis.rs` holds the number to the window's own font metrics).
pub(super) const X_BELOW_EM: f32 = 0.083;

/// How far a label of `size` points is raised, so that the middle of its x-height stands on the middle of the box that holds it, which is the axis of the card's controls:
/// the label's box is made `2 * x_lift` taller at the foot (`lifted`), and the centred box then puts the label's own line that much over the middle.
pub(super) fn x_lift(size: f32) -> f32 {
    size * X_BELOW_EM
}

/// `words`, raised to stand on the axis of the controls (`x_lift` at `size`): the middle of their x-height is on the middle of the row that they are in, to within the pixel.
pub(super) fn lifted(words: impl IntoElement, size: f32) -> Div {
    div().pb(px(2.0 * x_lift(size))).child(words)
}
/// What the kit's text area keeps free at the right of a line before it wraps it, over its own padding: a line that comes within this of its right edge is two rows (the kit's `RIGHT_MARGIN`, which
/// is private to it, so the window's tests ask the kit what it needs and hold this to the answer).
pub(super) const KIT_WRAP_MARGIN: f32 = 10.0;
/// What a line is kept short of the room by, to be said to fit it: what the kit's wrap keeps free (`KIT_WRAP_MARGIN`), and a point for what the layout rounds the room and the line to. A line that is within this
/// of the room's end is already two, so that the card is never a row with a word clipped in it. It was 6, which is the caret and no more: four points short of the kit, and where the chip is cut to give the words exactly
/// what they ask for, the kit wrapped a line that the card said was one.
pub(super) const FIT_SAFETY: f32 = KIT_WRAP_MARGIN + 1.0;
/// A line of more letters than this is never said to fit: the widest room that a row can give the text (the column is 780) is not as wide
/// as this many of the narrowest letters, so the text is not set only to be told that it is long, and a paste of a book is no work.
const LONGEST_LINE: usize = 300;
/// What a width is let go over by, so that a sum of fractions that comes to the width does not tip the card out of its shape.
const EPS: f32 = 0.01;
/// How high the field's own text grows at the most, whatever the pane is: 420 points, which holds `MAX_ROWS` lines of `LINE` (17 of 24 are 408).
pub(super) const MOST_HEIGHT: f32 = 420.0;
/// How much of its pane the field's text may take at the most (`most_rows`): three quarters.
pub(super) const MOST_SHARE: f32 = 0.75;
/// How much the composer keeps of a pane besides the lines of its text: the room over the text, the gap, one row of controls, the room under them, and the `S2` that the composer has
/// under the card. A card with a second row of controls (a pane too narrow for the model, the overflow and the send in one) keeps a row more than this, which only a pane of the narrowest
/// class has.
pub(super) const CARD_ROOM: f32 = TOP + GAP + CONTROLS + BOTTOM + S2;
/// How much of the Thread a pane keeps in view over the card at the least, whatever is written: three lines of the prose. A field that took the pane to its last point left the person
/// the card and nothing of what the agent said.
pub(super) const THREAD_KEPT: f32 = 3.0 * LINE;
/// How far in from its edge a chip of the card's row puts its first thing: 10. The parts of a chip stand 4 from each other (`S1`).
pub(super) const CARD_CHIP_SIDE: f32 = 10.0;
const _: () = assert!(MAX_ROWS as f32 * LINE <= MOST_HEIGHT, "the most rows are the whole lines that the most height holds");

/// How many rows of text the field may show in a pane `pane` points high (`None` while the pane has not been measured), where `over` points of the pane are taken by what stands over the
/// list (the bar of the find: `ChatView::find_room`): as many whole lines as three quarters of the pane hold, with no more room than `MOST_HEIGHT`, and so many that `THREAD_KEPT` points of
/// the Thread are left between what stands over the list and the card (`CARD_ROOM` with the lines in it). A short pane has fewer rows for it, so that a long text does not cover the bar of
/// the find and the whole of the Thread. No fewer rows than the one that an empty field has. Where the pane is not known the field has the most that it ever has (`MAX_ROWS`), so a pane that has
/// not been drawn yet does not make the card smaller than it will be.
pub(super) fn most_rows(pane: Option<f32>, over: f32) -> usize {
    let room = pane.map_or(MOST_HEIGHT, |height| (height * MOST_SHARE).min(MOST_HEIGHT).min(height - over - CARD_ROOM - THREAD_KEPT));
    ((room / LINE).floor() as usize).clamp(REST_ROWS, MAX_ROWS)
}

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
/// and the room is `TEXT_FLOOR` at least.
pub(super) fn shape(rows: usize, attached: bool, room: Option<f32>) -> Shape {
    match room {
        Some(room) if rows <= REST_ROWS && !attached && room + EPS >= TEXT_FLOOR => Shape::OneRow,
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

/// How far under the top of the card the chip of the model begins at rest: in the row it is centred in the 40 (`SIDE_CONTROLS` over it), in the stacked card it is the right of the
/// bottom row of controls, `BOTTOM` over the card's foot. The window asks `model_under_in` (a stacked card is higher than at rest where its text has grown); the tests ask this one.
#[cfg(test)]
pub(super) fn model_under(shape: Shape) -> f32 {
    model_under_in(shape, rest_height(shape))
}

/// `model_under` for a card that is `height` high now, which is more than at rest where the text has grown: the chip stands on the bottom row of the stacked card, so the more text
/// the card holds the lower it stands, and the room over it is the text's.
pub(super) fn model_under_in(shape: Shape, height: f32) -> f32 {
    match shape {
        Shape::OneRow => (ONE_ROW - CONTROLS) / 2.0,
        Shape::Stacked => height - BOTTOM - CONTROLS,
    }
}

/// How much room the row must give the text for `text` to be one line in it (its kit padding at both sides and what `FIT_SAFETY` keeps it short by included): `measure` says how wide a
/// line of it is, in points. None for an empty text, which asks for nothing, and for one that is no line of a row: it has a new line in it or is longer than any room (`LONGEST_LINE`),
/// and `measure` is not asked of it.
pub(super) fn room_for_line(text: &str, measure: impl FnOnce(&str) -> f32) -> Option<f32> {
    if text.is_empty() || text.contains('\n') || text.chars().take(LONGEST_LINE + 1).count() > LONGEST_LINE {
        return None;
    }
    Some(measure(text) + FIT_SAFETY + 2.0 * KIT_SIDE)
}

/// Whether `text` is one line in a row that gives the text `room` points (`room_for_line`).
pub(super) fn fits_one_line(text: &str, room: f32, measure: impl FnOnce(&str) -> f32) -> bool {
    text.is_empty() || room_for_line(text, measure).is_some_and(|needs| needs <= room + EPS)
}

/// How near two bars are in width to be the one bar: a quarter of a point, as the bar's own measure has it (`slots::Measured`).
const BAR_NEAR: f32 = 0.25;

/// What the frame before this one was, so far as the kit's text area can say it: the kit knows how many rows the words are in only once it has laid them out, at the width that the card gave them,
/// so this is read after a frame was drawn and is for the next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Last {
    /// Whether that frame was the one row. The stacked card gives the words the whole of its width, and what the kit says of them there says nothing of the row.
    pub row: bool,
    /// How many rows the kit's text area had the words in when it laid them out in that frame (none where it laid nothing out).
    pub kit_rows: usize,
    /// What the words asked of the row in that frame (`room_for_line`).
    pub wanted: f32,
}

/// Words that the estimate said were one line and the kit's text area laid out in more rows, in a card that was the one row. The card is not the row again for words that ask as much and for a bar that
/// is no wider (`holds`), so that an estimate that is short of the kit's wrap does not take the card back to the row in the next frame, to have it refused in the one after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Refusal {
    /// What the words asked of the row (`room_for_line`).
    wanted: f32,
    /// How wide the bar was, in points.
    bar: f32,
}

impl Refusal {
    /// Whether it still holds for words that ask `wanted` of the row in a bar `bar` wide: words that are no fewer in no more room are wrapped by the kit as the refused ones were. Fewer words, or a wider
    /// bar, are the estimate's to say again, and the kit's if the estimate says the row.
    fn holds(self, wanted: f32, bar: f32) -> bool {
        wanted + EPS >= self.wanted && bar <= self.bar + BAR_NEAR
    }
}

/// How many rows the card plans the words in, to be given to `shape`, and the refusal that it keeps: what the estimate says (`fits` is `fits_one_line`), and two where the kit's text area laid the words of the
/// frame before out in more than one row while the card was the row (`last`), for as long as that holds (`Refusal::holds`). The card is so the stacked one in the very next frame after the kit wraps the words, and
/// the estimate can keep them in the row only while the kit agrees. `wanted` is what the words ask of the row now, `bar` how wide the bar is, and `kept` the refusal that the frames before made.
pub(super) fn rows_planned(fits: bool, wanted: f32, bar: f32, last: Last, kept: Option<Refusal>) -> (usize, Option<Refusal>) {
    let refused = if last.row && last.kit_rows > REST_ROWS { Some(Refusal { wanted: last.wanted, bar }) } else { kept };
    let refused = refused.filter(|refusal| refusal.holds(wanted, bar));
    (if fits && refused.is_none() { REST_ROWS } else { REST_ROWS + 1 }, refused)
}

/// Whether the keyed edge is drawn (the one step of edge that says where the keyboard is, `design::keyed_edge`: it was a ring of 3 : 1 until his A1037a): only when the
/// field has the keyboard and the keyboard is what was used last. It is GPUI's `focus_visible` rule, worked out by hand, because the style can only be given to the
/// element that tracks the focus handle, and that is the kit's own. A field that opened with the focus, or that was clicked, is a field that is being pointed at and
/// wants no keyed edge.
pub(super) fn ring_shown(focused: bool, keyboard: bool) -> bool {
    focused && keyboard
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::{PROSE, PROSE_LINE};

    // Mended to the new numbers: the card stops at the most rows that 420 points hold (seventeen of 24), not at the ten of a smaller field.
    #[test]
    fn the_field_grows_by_a_line_for_each_row_and_stops_at_seventeen() {
        assert_eq!(MAX_ROWS, 17, "420 points hold seventeen lines of 24");
        assert_eq!(height(5, 1, 19.5), 145.5);
        assert_eq!(height(10, 1, 19.5), 243.0, "ten rows are no longer the most");
        assert_eq!(height(MAX_ROWS, 1, 19.5), 8.0 + 17.0 * 19.5 + 8.0 + 24.0 + 8.0);
        assert_eq!(height(MAX_ROWS + 1, 1, 19.5), height(MAX_ROWS, 1, 19.5), "past seventeen rows the text scrolls and the card does not grow");
        assert_eq!(height(400, 1, 19.5), height(MAX_ROWS, 1, 19.5));
    }

    #[test]
    fn a_bar_with_a_second_row_adds_a_row_and_the_room_between_and_never_takes_one_away() {
        assert_eq!(height(1, 2, 19.5), 67.5 + CONTROLS + S1, "the second row is a Send button's height and the gap");
        assert_eq!(height(1, 3, 19.5), 67.5 + 56.0, "three rows: three Send buttons of 24 and two gaps");
        assert_eq!(height(1, 5, 19.5), 67.5 + 112.0, "five rows: five Send buttons and four gaps");
        assert_eq!(height(1, 0, 19.5), 67.5, "a bar has one row at least, whatever was counted");
    }

    #[test]
    fn the_most_rows_are_three_quarters_of_the_pane_held_to_420_and_leave_the_thread_its_three_lines_and_one_at_the_least() {
        assert_eq!((MOST_HEIGHT, MOST_SHARE), (420.0, 0.75));
        // Where the pane is not known, the field has what it ever has at the most.
        assert_eq!(most_rows(None, 0.0), MAX_ROWS, "an unmeasured pane keeps the most that there is");
        assert_eq!(most_rows(None, 42.0), MAX_ROWS, "and so it does where the bar of the find is open: the pane is measured a frame later");
        // A tall pane is held to 420: the card of the most rows, the room that the composer keeps besides them and three lines of the Thread are 536, and three quarters of the pane hold the 408 of
        // seventeen lines from 544. Mended to the new fact (the line under the card is gone, and with it the 29 points that the composer kept for it): the room besides the lines is the
        // composer's 56 and the Thread's 72, 128, where it was 157 and the pane 565; it is now the three quarters that bind first.
        for pane in [544.0, 545.0, 700.0, 1400.0] {
            assert_eq!(most_rows(Some(pane), 0.0), 17, "a pane of {pane}");
        }
        assert_eq!(most_rows(Some(543.0), 0.0), 16, "a point less than the 544 where three quarters of the pane hold the most rows is a line less");
        // Mended to the new fact (a short pane keeps three lines of the Thread over the card): three quarters of a pane of 300 were nine lines, which with the composer's 56 besides are 272
        // points of 300 and left the Thread under its three lines. The card gives up the lines that the room of the composer and the three lines take: 300 less 128 is 172, seven lines and a part.
        assert_eq!(most_rows(Some(300.0), 0.0), 7);
        assert_eq!(most_rows(Some(480.0), 0.0), 14, "480 less 128 is 352: fourteen lines, where three quarters of 480 were fifteen");
        assert_eq!(most_rows(Some(320.0), 0.0), 8, "320 less 128 is 192, which is eight lines to the point");
        assert_eq!(most_rows(Some(319.0), 0.0), 7, "and a point less is seven");
        // The bar of the find takes its own room from the pane's, and the card gives the lines up for it.
        assert_eq!(most_rows(Some(300.0), 42.0), 5, "300 less 42 and 128 is 130: five lines and a part");
        assert_eq!(most_rows(Some(700.0), 70.0), MAX_ROWS, "a pane that holds the most rows, the bar of the find and three lines of the Thread has the most");
        // A pane that is nearly nothing keeps the one row that an empty field has, with the bar or without it.
        for pane in [0.0, 1.0, 30.0, 31.9, 150.0] {
            assert_eq!(most_rows(Some(pane), 0.0), REST_ROWS, "a pane of {pane}");
            assert_eq!(most_rows(Some(pane), 70.0), REST_ROWS, "a pane of {pane} with the bar");
        }
        // The most is never more than the field's own most, nor less than the rest, whatever the pane and what stands over its list; a taller pane never has fewer rows, and a bar never gives more.
        // Where it has more than the rest, the card, the three lines of the Thread and the bar all stand in the pane and the text is no more than three quarters of it.
        for over in [0.0, 42.0, 70.0] {
            let mut before = 0;
            for pane in (0..1600).step_by(7) {
                let rows = most_rows(Some(pane as f32), over);
                assert!((REST_ROWS..=MAX_ROWS).contains(&rows), "a pane of {pane} has {rows} rows");
                assert!(rows >= before, "a pane of {pane} has {rows} rows, fewer than the {before} of a shorter one");
                assert!(rows <= most_rows(Some(pane as f32), 0.0), "a pane of {pane} with something over its list has {rows} rows, more than it has without");
                assert!(rows as f32 * LINE <= (pane as f32 * MOST_SHARE).max(LINE) + 0.01, "a pane of {pane} is given {rows} rows, which are more than three quarters of it");
                if rows > REST_ROWS {
                    assert!(rows as f32 * LINE + CARD_ROOM + over + THREAD_KEPT <= pane as f32 + 0.01, "a pane of {pane} with {over} over its list has no room left for the Thread beside {rows} rows");
                }
                before = rows;
            }
        }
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
        // Mended to the new numbers (the room over the first line is 8, and the controls are 24): the stacked card was 80 and 176, and is 72 and 168. The one row is the fact that an empty field has, and it is not a copy of 72.
        assert_eq!((height(REST_ROWS, 1, LINE), height(5, 1, LINE)), (72.0, 168.0), "a stacked card of one row is 72 high and one of five rows 168");
    }

    #[test]
    fn the_ring_is_shown_only_while_the_keyboard_has_the_field() {
        assert!(ring_shown(true, true));
        assert!(!ring_shown(true, false), "a field that was clicked or opened with the focus has no ring");
        assert!(!ring_shown(false, true), "a field that does not have the keyboard shows none, whatever was typed last");
        assert!(!ring_shown(false, false));
    }

    /// The card's table (build163_thread_field_one_row): what the shape is, and what it costs, for every kind of field there is. The
    /// numbers are the owner's (`A617`): 40 at rest and with one line (44 until the controls were 24 and not 28), and from two lines, with a file, or in a room too
    /// narrow for the text, the card that was before the row, so that the pictures of the narrow panes and of the growing fields are what
    /// they were.
    #[test]
    fn the_card_is_one_row_of_40_at_rest_and_with_one_line_and_the_old_card_from_two_lines_or_a_file_or_a_narrow_room() {
        assert_eq!(ONE_ROW, 40.0, "the one row is the controls' 24 with 8 over and 8 under");
        let wide = Some(300.0);
        let rest = shape(REST_ROWS, false, wide);
        assert_eq!((rest, rest_height(rest)), (Shape::OneRow, 40.0), "an empty field is one row");
        assert_eq!(shape(1, false, wide), Shape::OneRow, "and so is a field with one line that fits");
        // From two lines it is the old card, by the old rule: a line more for each row, to seventeen. Mended to the new numbers (the room over the first line is 8, the controls are 24 and the most
        // rows are seventeen): the table was 104, 128, 176, 296 and 296 for two, three, five, ten and fourteen rows.
        for (rows, old) in [(2, 96.0), (3, 120.0), (5, 168.0), (10, 288.0), (14, 384.0), (17, 456.0), (20, 456.0)] {
            let now = shape(rows, false, wide);
            assert_eq!((now, card_height(now, rows, 1, LINE)), (Shape::Stacked, old), "{rows} rows are the card that they were");
        }
        // Something attached stands over the text, and the card makes room for it as it did.
        let with_file = shape(1, true, wide);
        assert_eq!((with_file, card_height(with_file, 1, 1, LINE)), (Shape::Stacked, 72.0), "a file or a quote is over the text, so the card is stacked");
        // A room that is too short for the words, or none at all (the controls do not fit beside the words' floor): the old card, as it was. Mended to the new fact (A910):
        // the floor is `TEXT_FLOOR` (the chip of the model says less before the words do), and `TEXT_LEAST` is what the chip's forms try to give them.
        for room in [Some(TEXT_FLOOR - 1.0), Some(0.0), Some(-20.0), None] {
            let narrow = shape(1, false, room);
            assert_eq!((narrow, rest_height(narrow)), (Shape::Stacked, 72.0), "a room of {room:?} is no row");
        }
        assert_eq!(shape(1, false, Some(TEXT_FLOOR)), Shape::OneRow, "a room of exactly the floor is a row");
        assert_eq!(shape(1, false, Some(TEXT_LEAST - 1.0)), Shape::OneRow, "and so is one under what the chip tries to give: never the stacked card for one line of words");
        // The one row is what it says whatever it was asked: it does not grow, for what grows is another shape.
        assert_eq!(card_height(Shape::OneRow, 7, 2, LINE), 40.0);
    }

    #[test]
    fn the_drawn_circles_are_one_size_the_whole_of_their_click_boxes_of_24() {
        // Mended to the new fact (his A1028, the form answer `discs`, and the composer's new numbers): the four round buttons are ONE disc, and the disc is the whole of its click
        // box, 24 across, 0.60 of the one row of 40 (it was 0.61 of 44, 26.84 across in a box of 28, and 0.61 of 40 would be 24.4, which does not fit the 24 that every control of the row is).
        assert!((PLUS_CIRCLE / ONE_ROW - 0.60).abs() < 0.0005, "{}", PLUS_CIRCLE / ONE_ROW);
        assert_eq!(SEND_CIRCLE, PLUS_CIRCLE, "the two round buttons of the row are one size");
        // The click boxes are the controls' 24 (Send and Stop are `SEND`), and the disc is its box, so what is seen is what a press finds.
        assert_eq!((CONTROLS, SEND), (24.0, 24.0), "the click box of every round control of the row is 24");
        assert_eq!((PLUS_CIRCLE, SEND_CIRCLE), (CONTROLS, SEND), "and the disc is the whole of it");
        // Send's circle is in the middle of its box, which fills it. In the stacked card the box ends `SIDE_CONTROLS` from the card's edge: its own distance from the edge is 0.20 of the height of the row there.
        let from_the_right = SIDE_CONTROLS + (CONTROLS - SEND_CIRCLE) / 2.0;
        assert!((from_the_right / ONE_ROW - 0.20).abs() < 0.005, "Send's circle is {from_the_right} from the right edge: {}", from_the_right / ONE_ROW);
        // The `+`'s circle is in the middle of its box too, and the box stays on the axis of the words (A933e): the circle's own edge is a little in from it, never out.
        let from_the_left = SIDE + (CONTROLS - PLUS_CIRCLE) / 2.0;
        assert!((SIDE..SIDE + 1.0).contains(&from_the_left), "the `+`'s circle is {from_the_left} from the left edge, its box on the axis at {SIDE}");
        // Mended to the new fact (his A1037g): in the one row the box of the round button that ends the row is `SEND_INSET` further in, so its circle stands where the `+`'s does at the other edge (it was 8.6 from
        // the right edge and 12.6 from the left, and he read the row as uneven; it is 12 and 12 now).
        assert!((SEND_INSET + from_the_right - from_the_left).abs() < 1e-4, "in the one row the two circles are one distance from the card's two edges: {} and {from_the_left}", SEND_INSET + from_the_right);
    }

    #[test]
    fn a_label_is_raised_by_its_x_height_so_that_its_middle_is_on_the_axis() {
        // The numbers of the owner's screenshot (A909c): a label of 12.5 points has its x-height middle 1.04 points under the middle of its box.
        assert!((x_lift(12.5) - 1.04).abs() < 0.01, "{}", x_lift(12.5));
        assert!((x_lift(15.0) - 1.245).abs() < 0.01, "{}", x_lift(15.0));
        assert_eq!(x_lift(0.0), 0.0);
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

    #[test]
    fn the_room_a_line_needs_is_its_width_and_what_is_kept_free_and_none_for_what_is_no_line_of_a_row() {
        assert_eq!(room_for_line("hello", |_| 40.0), Some(40.0 + FIT_SAFETY + 2.0 * KIT_SIDE));
        assert_eq!(room_for_line("", |_| unreachable!("an empty field is not measured")), None);
        assert_eq!(room_for_line("one\ntwo", |_| unreachable!("a new line is not measured")), None);
        assert_eq!(room_for_line(&"a".repeat(LONGEST_LINE + 1), |_| unreachable!("a line this long is not measured")), None);
        let needs = room_for_line("x", |_| 100.0).expect("a line of one letter is a line");
        assert!(fits_one_line("x", needs, |_| 100.0) && !fits_one_line("x", needs - 0.5, |_| 100.0), "the line fits the room it asks for, and not half a point less");
    }
}
