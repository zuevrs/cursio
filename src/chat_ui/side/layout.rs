//! Where the card of a side stands over its pane, as arithmetic of the pane's size in design points: data, so that each width is a test.
//!
//! The card is over the right part of the pane and moves nothing under it: the Thread keeps its rows, its field and its scroll where they were.
//! A pane narrower than `SHEET_BELOW` has no room for a card beside what it shows, so there it is a sheet over its lower half, the whole width
//! of the pane less the margin. The pane's size is what the last frame measured; before the first frame is measured the pane is taken as a
//! roomy one, which is right for nearly every window, and the frame after puts it where it belongs.

/// A pane narrower than this has a sheet over its lower half in place of a card at its right.
pub(in crate::chat_ui) const SHEET_BELOW: f32 = 480.0;
/// The room kept clear round the card, and the sheet's room at its sides and its foot.
pub(in crate::chat_ui) const MARGIN: f32 = 12.0;
/// The least and the most that the card is wide.
pub(in crate::chat_ui) const CARD_LEAST: f32 = 320.0;
pub(in crate::chat_ui) const CARD_MOST: f32 = 440.0;
/// The part of the pane's width that the card has, before the least and the most.
const SHARE: f32 = 0.46;
/// What is left of the pane's height under a card that has rows to list: the Thread's own field and the strips round it stay in view.
const FIELD_ROOM: f32 = 140.0;
/// The least and the most that the ROOM of a card with rows is high (the card itself is as high as its rows come to, and no higher than this room: `fit`).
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
    /// Over the lower half of the pane, `height` high, the width of the pane less the margin at each side.
    Sheet { height: f32 },
}

/// The room that the card may be as tall as in a pane of `room` points: the pane less the margin over and under it. It is what a sheet that is as tall as
/// what it says (a side that failed has no rows and no field, and its `Details` may be long) is held to, instead of the half of the pane.
pub(in crate::chat_ui) fn most_height(room: (f32, f32)) -> f32 {
    let (_, height) = if room.0 > 0.0 && room.1 > 0.0 { room } else { UNMEASURED };
    (height - 2.0 * MARGIN).max(1.0)
}

/// Where the card stands in a pane of `room` (width, height) points, which is `(0, 0)` until a frame has measured it.
pub(in crate::chat_ui) fn place(room: (f32, f32), has_rows: bool) -> Place {
    let (width, height) = if room.0 > 0.0 && room.1 > 0.0 { room } else { UNMEASURED };
    if width < SHEET_BELOW {
        let most = (height - MARGIN).max(1.0);
        return Place::Sheet { height: (height * SHEET_SHARE).max(SHEET_LEAST).min(most) };
    }
    let wide = (width * SHARE).clamp(CARD_LEAST, CARD_MOST).min(width - 2.0 * MARGIN);
    let tall = has_rows.then(|| (height - FIELD_ROOM - MARGIN).clamp(ROWS_LEAST, ROWS_MOST).min((height - 2.0 * MARGIN).max(1.0)));
    Place::Card { width: wide, height: tall }
}
