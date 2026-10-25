//! Where the card stands sideways: inside the pane that holds the Thread, with the first stop and the last of its track inside the composer's
//! field, at every width of a pane from 300 points up and whatever the window has beyond the pane (r86 of 2026-10-25: the card of Claude in a
//! pane of 480 points stood 21 points over the pane's right edge, and the layout lint of `chat_footer_gui.sh` and `chat_options_gui.sh` found it).
//!
//! The first menu opens over the model's chip, which stands a little way in from the pane's left edge, and the card is 288 points wide, so the
//! room at the right of the menu is enough only for a pane of some 610 points or more. Where it is not the card goes over the rows of the menu, as
//! far to the right as the pane allows: it covers the values and leaves the labels of the rows, which are at their left, to be read. The library's
//! own rule for a list that does not fit (`snap_to_window`) is the window's edge, and that is the pane's only where the pane has the window to
//! itself: a pane that has a rail, a panel or another pane beside it has less, so the pane's own span is what is asked (`Marks::pane_span`).
//! Every length here is in real points from the left of the window, the unit that the window tells the places of things in.

/// How far the composer's field stands in from the pane's edge: the margin of the Thread's column (`S4`). The card keeps this far from the
/// edge of the pane where the pane has room for it, so that its right edge is the field's.
pub const FIELD_INSET: f32 = 16.0;

/// The card's left edge. `menu` is the first menu's left and right edge, `pane` the pane's, `width` the card's width and `gap` how far a
/// list stands from the menu; `edge` is how far from the pane's edge the card is kept at most (`FIELD_INSET`, as real points).
///
/// The card stands beside the menu at its right where the pane has room for it there; else at its left where it has room there; else over
/// the rows of the menu, flush with the pane's right limit. A pane that is a little wider than the card has the card in the middle of it
/// (the margin is what is left over, half at each side), and a pane that is narrower than the card has it at the pane's left edge: no place
/// is inside such a pane, and the one that is nearest its edge is kept.
pub fn left_edge(menu: (f32, f32), pane: (f32, f32), width: f32, gap: f32, edge: f32) -> f32 {
    let edge = edge.min(((pane.1 - pane.0 - width) / 2.0).max(0.0));
    let (lowest, highest) = (pane.0 + edge, pane.1 - edge - width);
    if highest <= lowest {
        return lowest;
    }
    let (at_right, at_left) = (menu.1 + gap, menu.0 - gap - width);
    if at_right <= highest {
        at_right.max(lowest)
    } else if at_left >= lowest {
        at_left.min(highest)
    } else {
        highest
    }
}
