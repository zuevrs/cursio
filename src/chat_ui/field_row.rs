//! What the card keeps of its shape between frames, and how a frame decides it (`field::shape`): the one row, or the stacked card that it was
//! before the row. The rule and its numbers are in `field`; the room that the chips leave the text is `slots::one_row`; this is the
//! window's side, which reads what is written and what the bar measured last, puts the text where the shape says, and lets the card
//! go from one height to the other instead of being there in one frame.

use super::*;
use field::Shape;
use std::cell::Cell;
use std::rc::Rc;
use crate::design::{Form, Shaped};

/// How the card goes from one shape to the other when what is written makes the change: the speed of what opens and shuts, 200 ms outStrong
/// (`Tempo::OPEN`, as a tool's card or a thought opens). The layout is the new one in the first frame; only the height of the card (and the
/// room that the list above it has) goes from what it was to what the new shape is, so that the list does not jump by 36 points.
pub(super) const GLIDE: widgets::Tempo = widgets::Tempo::OPEN;

/// What the card measures of itself in the frame that it is drawn in, for the next: the card's own listener writes it and the move reads it.
/// Real points of the window, as drawn.
#[derive(Default)]
pub(super) struct Card {
    /// How high the card was drawn: what a move begins from, even a move that was on its way.
    pub drawn: Cell<f32>,
    /// How high what is inside it is when nothing holds it: what the move goes to.
    pub natural: Cell<f32>,
    /// How many rows the kit's text area had the words in when it laid them out in the frame that the card was drawn in (none before it, and after the next frame took it): what the shape of the next frame is
    /// planned by (`field::rows_planned`), for it is only after the layout that the kit knows.
    pub kit_rows: Cell<usize>,
    /// Whether the frame that the card was drawn in is the one row, which the listener of the card needs to ask for the next frame when the kit wraps the words in it.
    pub row_now: Cell<bool>,
}

/// A change of shape that what is written made, and from where the card goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Change {
    /// How high the card was drawn in the frame before, in real points.
    pub from: f32,
    /// Which change it is: each has a clock of its own.
    pub epoch: usize,
}

/// What the view keeps of the card's shape.
#[derive(Default)]
pub(super) struct Kept {
    /// The first menu of the model was asked for by its key (`ChatView::ask_model_menu_by_key`) and has not been dismissed since: the words in the field do not take it back (an open
    /// that the window wishes for is dropped where a person has begun to write, `Wish::at_draw`), for a key is a person's own word.
    pub model_by_key: Cell<bool>,
    /// What the bar measured of its controls in the frame that it was last drawn in: the widths that the shape of the next is decided from.
    pub seen: slots::Seen,
    /// How much room the words written in the field need to be one line (`field::room_for_line`), as the last frame's shape was decided by it; none where nothing is written or it is not one line.
    pub wanted: f32,
    /// What the card was in the frame drawn last; the stacked card before any.
    pub shape: Shape,
    /// What the card is at rest in this pane, with nothing written and nothing attached: what the band of an ended program and the room
    /// under an ask card are as high as, whatever is written at the moment.
    pub rest: Shape,
    /// Whether a frame has decided the shape yet: the first one is no change, and a card that comes up is not seen to grow.
    pub known: bool,
    /// What the card measured of itself in the last frame.
    pub card: Rc<Card>,
    /// The last change of shape that the writing made (a move that is over is a card that is as it is laid out).
    pub moved: Option<Change>,
    /// How many changes there have been.
    pub epoch: usize,
    /// The ink of the chevron while the model's chip is made (`None` the rest of the time, so that the other chips of the card keep the quiet words' ink they have).
    pub caret: Cell<Option<gpui_kit::Hsla>>,
    /// How many rows the field was last told it may grow to (`ChatView::settle_most_rows`): none before the first frame, which is the most that there is (`field::MAX_ROWS`).
    pub most_rows: Cell<Option<usize>>,
    /// The key of the menu of the access was pressed (`field_keys`) and no frame has served it yet.
    pub access_by_key: Cell<bool>,
    /// What the chip of the model is told in this frame: whether the menu of the access opens (`ChatView::serve_key_asks`). It is made again at each draw, so that a key that no chip was drawn to hear dies with
    /// its frame and does not open a chip that comes later.
    pub access_now: Rc<Cell<bool>>,
    /// The first menu that the key of the access opens in this frame has the list of the mode open and the keyboard in it (`model_menu::ModelMenuButton::mode_list_in`). Like `access_now`
    /// it dies with its frame: a menu that is opened by a press on the chip later is not opened at the mode.
    pub mode_list: Rc<Cell<bool>>,
    /// What the kit's text area refused of the one row, while it holds: words that the estimate said were one line and that the kit laid out in more (`field::Refusal`).
    pub refused: Option<field::Refusal>,
}

/// How wide `text` is set on one line in the field's own size, in points of the design: in the window's own font, rounded up to a whole point
/// as the layout takes a line of text, so that a line that is said to fit by this measure is not wrapped by the layout.
pub(super) fn width_of(window: &Window, text: &str) -> f32 {
    let run = window.text_style().to_run(text.len());
    f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(PROSE), &[run], None).width).ceil() / crate::scale::factor()
}

/// How high the card is when `done` of a move from `from` to `to` is done: on the curve of `GLIDE`, a whole number of points on the way (the layout
/// stands on whole points, and a card that is a fraction high would put the line on its edge a point off the edge in some frames), and exactly
/// `to` at its end.
pub(super) fn glided(from: f32, to: f32, done: f32) -> f32 {
    if done >= 1.0 {
        return to;
    }
    (from + (to - from) * GLIDE.curve.at(done)).round()
}

impl ChatView {
    /// How wide the bar of the card is in this pane, in points, for a frame that has none measured: the pane's own width less the margin
    /// of the column on both sides, at most the column, and what the card keeps at each side of its controls.
    fn bar_guess(&self) -> f32 {
        let card = self.thread_width().map_or(column_guess(), |thread| (thread - 2.0 * self.column_margin()).min(column_cap()));
        card - 2.0 * field::SIDE_CONTROLS
    }

    /// What the bar measured in the last frame, or what a typical bar is where none was drawn yet.
    fn bar_seen(&self) -> slots::Measured {
        self.row.seen.borrow().clone().unwrap_or_else(|| slots::Measured::typical(self.bar_guess()))
    }

    /// How much room the one row gives the text in this pane, in points, with the model's chip in the form that the ladder chooses (`slots::one_row`: the first of its three forms that
    /// leaves the words `field::TEXT_LEAST`, else the mark alone); none where even that leaves them less than `field::TEXT_FLOOR` (the card is stacked there).
    pub(super) fn row_room(&self) -> Option<f32> {
        let seen = self.bar_seen();
        let row = slots::one_row(seen.width, &seen.items, seen.short, seen.compact);
        row.fits.then_some(row.text)
    }

    /// `row_room` for words that need `wanted` points to be one line (`field::room_for_line`): the chips say less for them before the card is the stacked one for a line that the row can hold
    /// (`slots::one_row_for`).
    pub(super) fn row_room_for(&self, wanted: f32) -> Option<f32> {
        let seen = self.bar_seen();
        let row = slots::one_row_for(seen.width, &seen.items, seen.short, seen.compact, wanted);
        row.fits.then_some(row.text)
    }

    /// Which class the words of an empty field are chosen by (`hint_words`): the pane's, and no wider than the room that the row leaves them lets the words be whole: the longest
    /// are about 300 points and the middle ones 190, and a card whose chip of the model has the room round it gives the words less than the pane's class said (the owner's A910:
    /// the model is in the row), so the words are the longest of the class that fit, and never end in the middle of a letter at the chip. `words` says what the field
    /// says in a class (`hint_words` for a first message, `field_words` by what the Thread is doing).
    pub(super) fn hint_class(&self, window: &Window, words: impl Fn(narrow::Class) -> String) -> narrow::Class {
        let class = self.narrow_class();
        let (field::Shape::OneRow, Some(room)) = (self.row.rest, self.row_room()) else { return class };
        [narrow::Class::Wide, narrow::Class::Medium]
            .into_iter()
            .filter(|candidate| *candidate <= class)
            .find(|&candidate| field::fits_one_line(&words(candidate), room, |text| width_of(window, text)))
            .unwrap_or(narrow::Class::Small)
    }

    /// How high the field is at rest in this pane, as the last frame decided its shape: what the room under an ask card is made of.
    pub(super) fn field_at_rest(&self) -> f32 {
        field::rest_height(self.row.rest)
    }

    /// What the card is in this frame, and what it is at rest in this pane. The text is one line only if it has no new line and its width fits
    /// the room of the row (`field::fits_one_line`) and the kit's text area did not lay it out in more rows in the frame before, when that was the row (`field::rows_planned`); the room is what the bar
    /// measured last, so a card is never a row that the chips have no room for. `attached` is whether a file, a quote or an offer stands in the card over the text.
    ///
    /// A change of shape that the writing made (a new line, a file, the text cleared or sent) begins a move: the height of the card goes from
    /// what it was drawn at to what the new shape is (`field_glide`). A change that the pane made (its width, the chips: the card at rest is
    /// the other shape) is passed on at once, as a window dragged is, and so is the first frame of a card.
    pub(super) fn settle_shape(&mut self, attached: bool, window: &Window, cx: &App) -> Shape {
        // The card at rest has the chips as they are with nothing written; a line that is written has them say less for it where it needs the room (`slots::one_row_for`), and the bar of this
        // frame plans by the same number (`Kept::wanted`).
        let rest_room = self.row_room();
        let words = self.composer.read(cx).value();
        // What the frame before was and what the kit's text area made of the words in it, taken before the words of this frame are asked of the row: the kit knows its rows only after the layout.
        let last = field::Last { row: self.row.shape == Shape::OneRow, kit_rows: self.row.card.kit_rows.replace(0), wanted: self.row.wanted };
        self.row.wanted = field::room_for_line(words.as_ref(), |text| width_of(window, text)).unwrap_or(0.0);
        let room = self.row_room_for(self.row.wanted);
        let one_line = room.is_some_and(|room| field::fits_one_line(words.as_ref(), room, |text| width_of(window, text)));
        let (rows, refused) = field::rows_planned(one_line, self.row.wanted, self.bar_seen().width, last, self.row.refused);
        self.row.refused = refused;
        let (was, rest_was) = (self.row.shape, self.row.rest);
        self.row.rest = field::shape(field::REST_ROWS, false, rest_room);
        self.row.shape = field::shape(rows, attached, room);
        self.row.card.row_now.set(self.row.shape == Shape::OneRow);
        let from = self.row.card.drawn.get();
        if self.row.known && self.row.shape != was && self.row.rest == rest_was && from > 0.0 && widgets::moves() {
            self.row.epoch += 1;
            self.row.moved = Some(Change { from, epoch: self.row.epoch });
        }
        self.row.known = true;
        self.row.shape
    }

    /// Tells the field how many rows it may grow to in this pane (`field::most_rows`: three quarters of the pane, held to 420 points, and so that the bar of the find, when it is open, and three
    /// lines of the Thread stay in view over the card), where the pane's last frame says it is not the number it was told. The pane is measured in real points one frame after the card, so
    /// the first frame of a pane has the most that there is; nothing is asked of the field while the number stays, so a pane that is not being resized costs it nothing.
    pub(super) fn settle_most_rows(&mut self, cx: &mut Context<Self>) {
        let most = field::most_rows(self.rest.marks.pane_height().map(crate::scale::design), self.find_room());
        if self.row.most_rows.get().unwrap_or(field::MAX_ROWS) != most {
            self.composer.update(cx, |state, cx| state.set_auto_grow(field::REST_ROWS, most, cx));
        }
        self.row.most_rows.set(Some(most));
    }

    /// Whether the agent works now, as the field draws itself by it: the signs in it are quieter (`field::working`). The box is no other than at rest (his A1159b).
    pub(super) fn field_working(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some())
    }

    /// The field as it is drawn: its fill laid under it as a layer of its own, so that the card, which is a box with the words in it, keeps its own box and is not asked to change a colour that it does not hold.
    /// The fill is the field's ground in every state (his A1159b: Cursor's box has no working look, and stays as far off the ground as it is at rest). It has the card's corners, all four round.
    pub(super) fn field_filled(&self, field: AnyElement) -> AnyElement {
        let plate = div().absolute().top_0().left_0().size_full().shaped(Form::Composer).bg(design::block_fill(&self.theme));
        div().w_full().min_w_0().relative().child(plate).child(field).into_any_element()
    }

    /// `field` (the card, with what is inside it) as it goes from the height it had to the one that its shape gives it, where a change of
    /// shape was made and motion is wanted; as it is laid out where not. The card is clipped at the height that it has on the way, its
    /// edge and its ring follow it (they are as big as the card), and when the move is over nothing of it is left: the card is as high as
    /// what is in it, and grows with the text again.
    pub(super) fn field_glide(&self, field: Div) -> AnyElement {
        let Some(change) = self.row.moved.filter(|_| widgets::moves()) else {
            return field.into_any_element();
        };
        let card = self.row.card.clone();
        widgets::eased(true, field, ("chat-field-shape", change.epoch), GLIDE.time, move |field, done| {
            if done >= 1.0 {
                return field;
            }
            // What is inside it is as high as the last frame laid it out (the frame that the move began in has the old shape's number
            // here, and goes nowhere yet: it is at `from`, which is where `done` is zero).
            let height = crate::scale::raw(glided(change.from, card.natural.get().max(0.0), done));
            field.h(height).min_h(height).overflow_hidden()
        })
    }

    /// The card's own listener: it says how high the card was drawn and how high what is in it is (the first child is the box of what is in
    /// it, the second the edge, which is as big as the card), and how many rows the kit's text area has laid the words out in, which the next frame decides its shape by (`field::rows_planned`). Where
    /// the card is the row and the kit has the words in more, it asks for that next frame, so that the card is the stacked one at once and the words are not left over the edge of a row until something else draws.
    pub(super) fn card_listener(&self) -> impl Fn(Vec<gpui_kit::Bounds<gpui_kit::Pixels>>, &mut Window, &mut App) + 'static {
        let (card, composer) = (self.row.card.clone(), self.composer.clone());
        move |bounds, window, cx| {
            if let [inside, edge, ..] = bounds.as_slice() {
                card.natural.set(f32::from(inside.size.height));
                card.drawn.set(f32::from(edge.size.height));
            }
            let rows = composer.read(cx).display_map().wrap_row_count();
            card.kit_rows.set(rows);
            if card.row_now.get() && rows > field::REST_ROWS {
                window.request_animation_frame();
            }
        }
    }

    /// The text of the one row: the field's text in a box as high as the row with the text in the middle of it, which gives the field the
    /// keyboard when it is pressed, as the area over the text does in the stacked card. The line is raised by its x-height (`field::x_lift`), so that the middle of the letters
    /// stands on the axis of the `+`, the model's chip, the voice and the send: its box (`chat-words-line`, as high as the line and twice the lift) is centred on that axis and
    /// the line is in the upper part of it. The box that centres it is as high as the controls beside it (`slots::HEIGHT`) and not `h_full`: the bar lays this text out as a root, where a
    /// height in per cent has nothing to be per cent of and is the line's own, so the text stood at the TOP of the band, three quarters of a point over the axis (build305, item 7).
    ///
    /// The text is one line high here whatever the kit says: it sizes its area by the rows it counted at the width the area had before the frame, so in the frame of a letter that makes the chip say less
    /// (the area is wider then) it can be a row too high for that one frame, which stood the line a row's half over the top of the card. A line that the kit does lay out in two is the stacked card in the next frame.
    pub(super) fn row_text(&self, input: Div, usable: bool, cx: &mut Context<Self>) -> AnyElement {
        div()
            .w_full()
            .h(px(slots::HEIGHT))
            .min_w_0()
            .flex()
            .items_center()
            .child(named(div().flex_1().min_w_0().pb(px(2.0 * field::x_lift(PROSE))).child(input.max_h(px(field::LINE)).overflow_hidden()), || "chat-words-line".to_string()))
            .when(usable, |this| {
                this.cursor_text().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| window.focus(&this.focus, cx)),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_goes_from_its_height_to_the_new_one_on_the_curve_and_ends_exactly_there() {
        for (from, to) in [(44.0f32, 80.0f32), (44.0, 104.0), (104.0, 44.0), (80.0, 44.0), (44.0, 296.0)] {
            assert_eq!(glided(from, to, 0.0), from, "a move that has not begun is where it was");
            assert_eq!(glided(from, to, 1.0), to, "a move that is over is where it goes, to the last bit");
            assert_eq!(glided(from, to, 3.0), to, "and later is no further");
            let mut last = from;
            for step in 1..=20 {
                let now = glided(from, to, step as f32 / 20.0);
                let (low, high) = (from.min(to), from.max(to));
                assert!(now >= low - 1e-3 && now <= high + 1e-3, "{now} is between {from} and {to}: the card does not pass its end");
                assert!((now - to).abs() <= (last - to).abs() + 1e-3, "the card comes nearer to its end at every step ({last} then {now})");
                last = now;
            }
        }
    }

    #[test]
    fn the_card_is_a_whole_number_of_points_high_on_the_way() {
        for (from, to) in [(44.0f32, 80.0f32), (44.0, 133.0), (133.0, 44.0), (80.0, 44.0)] {
            for step in 0..40 {
                let now = glided(from, to, step as f32 / 40.0);
                assert_eq!(now.fract(), 0.0, "{now} is a whole number of points (from {from} to {to}, step {step})");
            }
        }
    }

    #[test]
    fn a_move_is_quick_at_first_and_settles_as_what_opens_and_shuts_does() {
        let middle = glided(0.0, 100.0, 0.5);
        assert!(middle > 50.0, "outStrong has gone further than half at half the time ({middle})");
        assert_eq!(GLIDE, widgets::Tempo::OPEN, "the card moves as a tool's card opens: one speed for what opens");
    }
}
