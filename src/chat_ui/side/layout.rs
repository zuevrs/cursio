//! Where the card of a side stands over its pane, as arithmetic of the pane's size in design points: data, so that each width is a test.
//!
//! The card is over the right part of the pane and moves nothing under it: the Thread keeps its rows, its field and its scroll where they were. Where the pane is
//! wide enough to leave a free gutter at the right of the Thread's column that holds a card, the card comes in that gutter and covers none of the column (`first_width`).
//! A pane narrower than `SHEET_BELOW` has no room for a card beside what it shows, so there it is a sheet over the lower half of the pane, on the edges of the
//! Thread's field (the column's own margin, told by the Thread: `ChatView::side_card`). Neither covers the Thread's own field: a card ends and a sheet stands above the `FIELD_ROOM` that the foot of the
//! pane keeps (`over_the_field`, `sheet_foot`), so that the field and its send button stay in view and in reach under either. The pane's size is what
//! the last frame measured; before the first frame is measured the pane is taken as a roomy one, which is right for nearly every window, and the frame
//! after puts it where it belongs.
//!
//! A card, and only a card, can be taken by the person's hand (`build279_side_card_moves_and_resizes`): carried by its head, and made wider by its left
//! edge and taller by its bottom edge. `place` stays the place the card COMES at; what the hand made is a record (`SideCardState`) that `stand` lays over
//! that place, every frame, within the pane less its margin: a pane made smaller holds the card back inside it without writing over the record, so a
//! pane made big again gives the card back where it was put. `dragged` is the record that a press on the head or on an edge makes of where the pointer
//! went. All of it is arithmetic of design points, and each rule is a test (`grips_tests`).

use super::fit;
use crate::chat_ui::column::column_cap;
use crate::config::SideCardState;

/// A pane narrower than this has a sheet over the lower half of the pane in place of a card at its right.
pub(in crate::chat_ui) const SHEET_BELOW: f32 = 480.0;
/// The room kept clear round the card, and the sheet's room at its foot (at its sides a sheet stands on the Thread's column: `Place::Sheet`).
pub(in crate::chat_ui) const MARGIN: f32 = 12.0;
/// The least and the most that the card is wide.
pub(in crate::chat_ui) const CARD_LEAST: f32 = 320.0;
pub(in crate::chat_ui) const CARD_MOST: f32 = 440.0;
/// The part of the pane's width that the card has, before the least and the most.
const SHARE: f32 = 0.46;
/// What is left of the pane's height under a card that has rows to list, and under a sheet: the Thread's own field and the strips round it stay in view.
const FIELD_ROOM: f32 = 140.0;
/// The least and the most that the ROOM over the Thread's field is high (the card or the sheet is as high as its rows come to, and no higher than this room: `fit`).
const ROWS_LEAST: f32 = 220.0;
const ROWS_MOST: f32 = 640.0;
/// The part of the pane's height that a sheet has, and the least it is high.
const SHEET_SHARE: f32 = 0.5;
const SHEET_LEAST: f32 = 200.0;
/// What a pane is taken to be before it is measured.
pub(in crate::chat_ui) const UNMEASURED: (f32, f32) = (860.0, 700.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::chat_ui) enum Place {
    /// At the right of the pane, `width` wide, from the top margin down. `height` is none while the card has only its head and its field, which
    /// is as high as they are, and once there are rows to list it is the most that the card may be high, the room it has (`fit` takes it down to
    /// what the rows come to, so that a short answer leaves no void).
    Card { width: f32, height: Option<f32> },
    /// Over the lower half of the pane, `height` high, from the left edge of the Thread's field to its right edge (b4647), its foot above the Thread's own field
    /// (`sheet_foot`).
    Sheet { height: f32 },
}

/// The pane as it is measured, and as a roomy one before a frame has measured it.
fn measured(room: (f32, f32)) -> (f32, f32) {
    if room.0 > 0.0 && room.1 > 0.0 { room } else { UNMEASURED }
}

/// The room that a card or a sheet may be as tall as in a pane `height` points high, so that the Thread's own field and its send button stay in view under it:
/// the pane less the `FIELD_ROOM` kept under it and the margin over it, between the least a list is left and the most a card is. A pane too low for that gives
/// the pane less the margin over and under, which is less, and the field is under it then.
fn over_the_field(height: f32) -> f32 {
    (height - FIELD_ROOM - MARGIN).clamp(ROWS_LEAST, ROWS_MOST).min((height - 2.0 * MARGIN).max(1.0))
}

/// The room that a sheet that is as tall as what it says may be high in a pane of `room` points (a side that failed has no rows and no field, and its
/// `Details` may be long): the room over the Thread's field that a card with rows has, instead of the half of the pane.
pub(in crate::chat_ui) fn most_height(room: (f32, f32)) -> f32 {
    over_the_field(measured(room).1)
}

/// How far the foot of a sheet `high` points high stands from the foot of its pane: the `FIELD_ROOM`, where the foot of a card with rows ends at the most, so
/// that the Thread's own field and its send button are not under the sheet. A pane too low for the sheet to stand there with its margin over it lowers it, down
/// to the margin, which is what it always had, and the top of the field is under it then.
pub(in crate::chat_ui) fn sheet_foot(room: (f32, f32), high: f32) -> f32 {
    let (_, height) = measured(room);
    FIELD_ROOM.min(height - MARGIN - high).max(MARGIN)
}

/// What the pane leaves free at the right of the Thread's column for a card, less the margin that the card keeps at the pane's edge. The column is centred in the pane and no wider
/// than the step the settings chose (`column_cap`), so each side of it has half of what the column leaves; a pane that is not wider than the column leaves none.
fn gutter(width: f32) -> f32 {
    (width - column_cap().min(width)) / 2.0 - MARGIN
}

/// How wide the card comes in a pane `width` points wide. Where the free gutter at the right of the Thread's column is a card's least or more, the card stands in it, as wide as the
/// gutter up to the most a card is, and covers none of the column: it began over the column's last words and the end of the person's box in every pane. It keeps the margin's room
/// between itself and the column's end, as it keeps it at the pane's edge, wherever the gutter has that much beyond the card's least (in a gutter that has less the card is as narrow as
/// it may be, and the room that is left is what stands between). A pane that has no such gutter has the card lie over the column's end as it did, at its share of the pane (the pane is
/// what is short there, and the card cannot be narrower than its least).
fn first_width(width: f32) -> f32 {
    let free = gutter(width);
    if free >= CARD_LEAST { (free - MARGIN).clamp(CARD_LEAST, CARD_MOST) } else { (width * SHARE).clamp(CARD_LEAST, CARD_MOST).min(width - 2.0 * MARGIN) }
}

/// Where the card stands in a pane of `room` (width, height) points, which is `(0, 0)` until a frame has measured it.
pub(in crate::chat_ui) fn place(room: (f32, f32), has_rows: bool) -> Place {
    let (width, height) = measured(room);
    if width < SHEET_BELOW {
        return Place::Sheet { height: (height * SHEET_SHARE).max(SHEET_LEAST).min(over_the_field(height)) };
    }
    let tall = has_rows.then(|| over_the_field(height));
    Place::Card { width: first_width(width), height: tall }
}

/// What the hand has hold of: the head, which carries the card, or the edge or the corner that sizes it. The card stands at the right of its pane and hangs
/// from the top margin, so its right edge and its top stay where they are and only the left edge, the bottom edge and the corner between them move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Grip {
    Head,
    Left,
    Bottom,
    Corner,
}

/// What a press on the head or on an edge holds while the pointer is taken along (design points): where the pointer pressed, how big the card was drawn, how
/// far it was carried from the place it comes at, and what the hand had made of it before. A drag measures from these and never from the card as it moves,
/// so that the place under the pointer stays under it and a drag that goes back ends where it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::chat_ui) struct Held {
    pub grip: Grip,
    pub from: (f32, f32),
    pub size: (f32, f32),
    pub carried: (f32, f32),
    pub before: Option<SideCardState>,
}

/// The room that a card is put in: the pane less the margin all round it (a pane smaller than its margins still has a point, never less).
fn field(room: (f32, f32)) -> (f32, f32) {
    let (width, height) = measured(room);
    ((width - 2.0 * MARGIN).max(1.0), (height - 2.0 * MARGIN).max(1.0))
}

/// A number that a hand or a newer build wrote into the layout is only a number when it is one.
fn number(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// The width the card has when the hand made it: that width between the least a card is wide and the room (the pane less the margin at each side), or the
/// width the card comes with when the hand never took the edge.
fn made_width(room: (f32, f32), own: f32, made: Option<&SideCardState>) -> f32 {
    let most = field(room).0;
    match made.and_then(|made| made.width).filter(|width| width.is_finite()) {
        Some(width) => width.clamp(CARD_LEAST.min(most), most),
        None => own,
    }
}

/// The height the card has when the hand made it: between the least that a card with rows is high (`fit::LEAST`: its head, a row and its field) and the room
/// (the pane less the margin over and under it). None when the hand never took the bottom edge: the card is as high as its rows. A card with no rows yet is
/// lower than the least (its head and its field only), and is made that high as soon as its foot is taken.
fn made_height(room: (f32, f32), made: Option<&SideCardState>) -> Option<f32> {
    let most = field(room).1;
    made.and_then(|made| made.height).filter(|height| height.is_finite()).map(|height| height.clamp(fit::LEAST.min(most), most))
}

/// How far a card `size` big (width, height) is carried from the place it comes at, as the pane holds it: to the left and down, never to the right of the
/// right margin nor above the top margin, and never so far that the card is past the left margin or the margin at the foot. A card so big that it has no
/// room to be carried is not carried at all.
pub(in crate::chat_ui) fn carried(room: (f32, f32), made: Option<&SideCardState>, (width, height): (f32, f32)) -> (f32, f32) {
    let (room_width, room_height) = field(room);
    let made = made.copied().unwrap_or_default();
    (number(made.dx).clamp(-(room_width - width).max(0.0), 0.0), number(made.dy).clamp(0.0, (room_height - height).max(0.0)))
}

/// Where a card stands once the hand's record is laid over the place it comes at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::chat_ui) struct Stand {
    /// The card's width and height, as `Place` says them: the width the hand made, and a height that the hand made (exactly that) or the most that the
    /// rows may come to (`fit` takes it down).
    pub place: Place,
    /// How far the card's right edge stands from the pane's right edge, and its top edge from the pane's top: the margin for each, less how far the card
    /// was carried.
    pub right: f32,
    pub top: f32,
    /// The height that the hand gave the card, when it did: the card is exactly that high, with rows or without.
    pub given: Option<f32>,
}

/// `place` with the person's hand laid over it. `shown` is the size the card was drawn at in the last frame: a card that is as high as its rows has no height
/// to say before it is drawn, and how far it may be carried down is measured with the height it has. A sheet is not touched: it stands as it did, wherever
/// the card was put, and a pane made wide again gives the card back.
pub(in crate::chat_ui) fn stand(place: Place, room: (f32, f32), made: Option<&SideCardState>, shown: (f32, f32)) -> Stand {
    let Place::Card { width, height } = place else {
        return Stand { place, right: MARGIN, top: MARGIN, given: None };
    };
    let room = measured(room);
    let width = made_width(room, width, made);
    let given = made_height(room, made);
    let (dx, dy) = carried(room, made, (width, given.unwrap_or(shown.1)));
    // A card with rows is no taller than the room under its top; one that the hand made is the height it was made.
    let height = match given {
        Some(given) => Some(given),
        None => height.map(|most| most.min(field(room).1 - dy).max(1.0)),
    };
    Stand { place: Place::Card { width, height }, right: MARGIN - dx, top: MARGIN + dy, given }
}

/// What the hand has made of the card when the pointer, which pressed where `held` says, has gone to `to` (design points); None when that is the place and
/// the size that the card comes with. The head carries the card; the left edge makes it wider (its right edge stays where it is, so the card grows to the
/// left); the bottom edge makes it taller (its top stays); the corner does both. Every size is held to the least and the most that `stand` holds it to, and
/// the card is never carried past the pane's margin.
pub(in crate::chat_ui) fn dragged(room: (f32, f32), held: &Held, to: (f32, f32)) -> Option<SideCardState> {
    let (room_width, room_height) = field(room);
    // A pointer that is not anywhere (a number that is not one) has gone nowhere.
    let (along, down) = (number(to.0 - held.from.0), number(to.1 - held.from.1));
    let ((width, height), (dx, dy)) = (held.size, held.carried);
    let before = held.before.unwrap_or_default();
    let wider = || {
        let most = (room_width + dx).max(1.0);
        (width - along).clamp(CARD_LEAST.min(most), most)
    };
    let taller = || {
        let most = (room_height - dy).max(1.0);
        (height + down).clamp(fit::LEAST.min(most), most)
    };
    let made = match held.grip {
        Grip::Head => SideCardState {
            dx: (dx + along).clamp(-(room_width - width).max(0.0), 0.0),
            dy: (dy + down).clamp(0.0, (room_height - height).max(0.0)),
            ..before
        },
        Grip::Left => SideCardState { dx, dy, width: Some(wider()), height: before.height },
        Grip::Bottom => SideCardState { dx, dy, width: before.width, height: Some(taller()) },
        Grip::Corner => SideCardState { dx, dy, width: Some(wider()), height: Some(taller()) },
    };
    (made != SideCardState::default()).then_some(made)
}
