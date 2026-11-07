//! What the card keeps of its shape between frames, and how a frame decides it (`field::shape`): the one row, or the stacked card that it was
//! before the row. The rule and its numbers are in `field`; the room that the chips leave the text is `slots::one_row`; this is the
//! window's side, which reads what is written and what the bar measured last and puts the text where the shape says.

use super::*;
use field::Shape;

/// Whether the card may be the one row at all. It is off in the commit that puts every reader of the card's height on `field`: the card is the
/// stacked one of 80 everywhere then, as it was, and nothing moves (the pictures and the old pins say so). The commit after it turns this on.
const ROW_ON: bool = false;

/// What the view keeps of the card's shape.
#[derive(Default)]
pub(super) struct Kept {
    /// What the bar measured of its controls in the frame that it was last drawn in: the widths that the shape of the next is decided from.
    pub seen: slots::Seen,
    /// What the card was in the frame drawn last; the stacked card before any.
    pub shape: Shape,
    /// What the card is at rest in this pane, with nothing written and nothing attached: what the band of an ended program and the room
    /// under an ask card are as high as, whatever is written at the moment.
    pub rest: Shape,
}

/// How wide `text` is set on one line in the field's own size, in points of the design: in the window's own font, rounded up to a whole point
/// as the layout takes a line of text, so that a line that is said to fit by this measure is not wrapped by the layout.
fn width_of(window: &Window, text: &str) -> f32 {
    let run = window.text_style().to_run(text.len());
    f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(PROSE), &[run], None).width).ceil() / crate::scale::factor()
}

impl ChatView {
    /// How wide the bar of the card is in this pane, in points, for a frame that has none measured: the pane's own width less the margin
    /// of the column on both sides, at most the column, and what the card keeps at each side of its controls.
    fn bar_guess(&self) -> f32 {
        let card = self.thread_width().map_or(COLUMN, |thread| (thread - 2.0 * self.column_margin()).min(COLUMN));
        card - 2.0 * field::SIDE_CONTROLS
    }

    /// What the bar measured in the last frame, or what a typical bar is where none was drawn yet.
    fn bar_seen(&self) -> slots::Measured {
        self.row.seen.borrow().clone().unwrap_or_else(|| slots::Measured::typical(self.bar_guess()))
    }

    /// How much room the one row gives the text in this pane, in points; none where the controls leave it less than `field::TEXT_LEAST` (the
    /// card is stacked there) or the model would have to be cut to give it that.
    pub(super) fn row_room(&self) -> Option<f32> {
        if !ROW_ON {
            return None;
        }
        let seen = self.bar_seen();
        let row = slots::one_row(seen.width, &seen.items, seen.bare);
        row.fits.then_some(row.text)
    }

    /// How high the field is at rest in this pane, as the last frame decided its shape: what the room under an ask card is made of.
    pub(super) fn field_at_rest(&self) -> f32 {
        field::rest_height(self.row.rest)
    }

    /// What the card is in this frame, and what it is at rest in this pane. The text is one line only if it has no new line and its width fits
    /// the room of the row (`field::fits_one_line`); the room is what the bar measured last, so a card is never a row that the chips have
    /// no room for. `attached` is whether a file, a quote or an offer stands in the card over the text.
    pub(super) fn settle_shape(&mut self, attached: bool, window: &Window, cx: &App) -> Shape {
        let room = self.row_room();
        let one_line = room.is_some_and(|room| field::fits_one_line(self.composer.read(cx).value().as_ref(), room, |text| width_of(window, text)));
        let rows = if one_line { field::REST_ROWS } else { field::REST_ROWS + 1 };
        self.row.rest = field::shape(field::REST_ROWS, false, room);
        self.row.shape = field::shape(rows, attached, room);
        self.row.shape
    }

    /// The text of the one row: the field's text in a box as high as the row with the text in the middle of it, which gives the field the
    /// keyboard when it is pressed, as the area over the text does in the stacked card.
    pub(super) fn row_text(&self, input: Div, usable: bool, cx: &mut Context<Self>) -> AnyElement {
        div()
            .w_full()
            .h_full()
            .min_w_0()
            .flex()
            .items_center()
            .child(input.flex_1())
            .when(usable, |this| {
                this.cursor_text().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| window.focus(&this.focus, cx)),
                )
            })
            .into_any_element()
    }
}
