//! The one trigger of what a card of the Thread keeps behind a word: `Details`, and after it the chevron that every disclosure of the Thread has.
//!
//! The failed card and the ended band drew it as the word with a triangle in the same text, the card of a sign-in as the bare word that became `Hide` when it was open, and a note as that word in a
//! chip of 24 points: three drawings of one thing. Now there is one: the word, 4 points, and the chevron (right while it is shut, down while it is open), as the `Collapsible` of the reference sets its
//! label and its chevron apart (base gap 4, the chevron last). The caller gives it its id, its press, its ink and what its word does under the pointer.

use crate::assets;
use crate::scale::px;
use gpui_kit::{Div, Hsla, ParentElement, Styled, div};

/// How far the chevron stands from the word, in points.
const GAP: f32 = 4.0;

/// How big the chevron is, in points: the small picture that stands beside words (`controls::ICON_SMALL`, 12), the size of the chevron of every line of the Thread that opens (`chat_ui::rich::chevron`).
pub(crate) const CHEVRON: f32 = crate::controls::ICON_SMALL;

/// The word and the chevron of a trigger that opens (`open` false: it points right) or shuts (`open` true: it points down) what stands behind it. The word takes the ink of the line it is in.
pub(crate) fn details_trigger(open: bool, faint: Hsla) -> Div {
    // The size is written by its name here, for `look_rules` reads the name of a picture's size at the call.
    let chevron = crate::workspace::glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, crate::controls::ICON_SMALL, faint);
    div().flex().flex_none().items_center().gap(px(GAP)).child(tr!(super::words::DETAILS)).child(chevron)
}
