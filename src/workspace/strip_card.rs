//! The card of a tab of the strip, hung from the chip and not from the pointer (b3989), and the card of a pane, hung from its head. GPUI sets a tooltip a point under the pointer and flips it above the
//! pointer where it does not fit, and the pointer rests on the middle of a chip, so the card's edge lay across the labels of the chips beside (and on a head, across its tools). The card is the same card,
//! set in room on the side of it that the pointer is on: as much as brings the card's edge to where what opens from the bar stands (`opens_from.rs`: `OPENS_CLEAR` clear of the capsule, under it along
//! the top and over it at the foot, `bar_at_foot`), which is the place that a menu of the same control has.
//! That room is part of the box that GPUI keeps the card open for while the pointer is in it, and it lies over the chips beside this one, so a card hung this way draws nothing while the pointer is on the
//! row of the chips and not on its own chip: the card of the chip that the pointer has gone to comes in its place.

use super::*;
use gpui_kit::{AnyView, App, Bounds, Pixels, Point};

/// A card as it hangs: the card, and what it needs to know of its chip (a card of the strip) to give way to the chip beside.
struct Hung {
    card: AnyView,
    /// The strip's row and the slot of the chip in it: none for the card of a head, which has no chips beside it to give way to.
    chip: Option<(ScrollHandle, usize)>,
    /// Whether the card hangs under what it is for (the strip is at the top, the head is a head) and not over it (the strip is at the foot).
    under: bool,
    /// The room on the pointer's side of the card that brings its edge to the place that the bar gives it.
    room: Pixels,
    /// How far the card is drawn to the left of where GPUI sets it, so that a card of a head stays in the pane it is for (`left_by`); nothing for the card of a chip.
    left: Pixels,
}

/// Where the chip at `slot` of the strip is drawn. GPUI keeps the box of each child of a scrolling row where the row laid it out, and the scroll moves what is drawn from there (a strip scrolled by
/// 132 draws its second chip where it laid out its first), so the scroll is added before the box is held up to the pointer: with it left out, a strip that holds more tabs than it shows never
/// had a card, for the pointer was never on the box that was kept for the chip it rested on.
fn drawn_at(strip: &ScrollHandle, slot: usize) -> Option<Bounds<Pixels>> {
    strip.bounds_for_item(slot).map(|laid| Bounds::new(laid.origin + strip.offset(), laid.size))
}

impl Hung {
    /// Whether the pointer is on the row of the chips but not on this one.
    fn beside(&self, pointer: Point<Pixels>) -> bool {
        let Some((strip, slot)) = &self.chip else { return false };
        drawn_at(strip, *slot).is_some_and(|chip| {
            let in_the_row = if self.under { pointer.y < chip.bottom() } else { pointer.y > chip.top() };
            in_the_row && !chip.contains(&pointer)
        })
    }
}

impl Render for Hung {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (under, room) = (self.under, self.room);
        let beside = self.beside(window.mouse_position());
        let card = if self.left > gpui_kit::px(0.0) {
            div().relative().left(-self.left).child(self.card.clone()).into_any_element()
        } else {
            self.card.clone().into_any_element()
        };
        div().when(!beside, |this| this.when(under, |this| this.pt(room)).when(!under, |this| this.pb(room)).child(card))
    }
}

/// The room that brings the near edge of a card that GPUI sets a point from the pointer to `edge` (real points from the window's top): the pointer is where it was when the card was built, the card's top
/// is a point under it, and its foot a point over it where the card goes over what it is for.
fn room_to(edge: Pixels, pointer: Pixels, under: bool) -> Pixels {
    let room = if under { edge - (pointer + gpui_kit::px(1.0)) } else { (pointer - gpui_kit::px(1.0)) - edge };
    room.max(gpui_kit::px(0.0))
}

/// `card`, what makes the card of the chip that stands at `slot` of the strip's row (`strip`, the `tab_scroll`), as what makes it hang from where the bar puts what opens from it: `edge` is the card's
/// near edge, real points from the window's top (`Workspace::bar_card_edge`), and `under` is where the card goes (`!bar_at_foot`). A chip of the pinned row has no slot in the scrolling one, and keeps its
/// card where GPUI sets it.
pub(super) fn hung(
    strip: ScrollHandle,
    card: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
    slot: Option<usize>,
    under: bool,
    edge: Pixels,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        let view = card(window, cx);
        let Some(slot) = slot.filter(|slot| drawn_at(&strip, *slot).is_some()) else {
            return view;
        };
        let room = room_to(edge, window.mouse_position().y, under);
        cx.new(|_| Hung { card: view, chip: Some((strip.clone(), slot)), under, room, left: gpui_kit::px(0.0) }).into()
    }
}

/// How far from the pane's side a card that is kept in its pane stands at the nearest.
const PANE_CLEAR: f32 = 8.0;

/// How far to the left of where GPUI sets it a card of `width` hung from a pointer at `at` is drawn so that it stays in its own pane: `pane` is the pane's left and right side and `window` the width of
/// the window, all in real points from the window's left. GPUI sets a card a point right of the pointer and brings it back to the window's edge where it would pass that, which is all it knows of an
/// edge; a pane that has another beside it has an edge of its own, and a card that crossed it lay over the next pane's find field (the pane's card hangs from the pointer, and the pointer rests on
/// the head wherever it is). The card is brought back by what it passes, never past `PANE_CLEAR` from the pane's left side: a card wider than its pane stands at that side and passes the other,
/// as no way of drawing it avoids.
fn left_by(pane: (f32, f32), at: f32, width: f32, window: f32) -> f32 {
    let origin = (at + 1.0).min(window - width).max(0.0);
    let passes = origin + width - (pane.1 - PANE_CLEAR);
    let to_give = (origin - (pane.0 + PANE_CLEAR)).max(0.0);
    passes.clamp(0.0, to_give)
}

/// `card`, what makes the card of a pane, as what makes it hang from the pane's head: its top edge at `edge` (real points from the window's top), which is `OPENS_CLEAR` under the head's tools, so that the
/// card does not lie over the tools of the head it is for (b4483: it was 320 by 92 at the pointer and covered the first of them), and its sides inside the pane, whose left and right side are `pane`
/// (real points from the window's left).
pub(super) fn hung_from_head(
    card: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
    edge: Pixels,
    pane: (Pixels, Pixels),
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        let view = card(window, cx);
        let pointer = window.mouse_position();
        let room = room_to(edge, pointer.y, true);
        let sides = (f32::from(pane.0), f32::from(pane.1));
        let left = gpui_kit::px(left_by(sides, f32::from(pointer.x), super::tab_facts::WIDTH, f32::from(window.viewport_size().width)));
        cx.new(|_| Hung { card: view, chip: None, under: true, room, left }).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;

    #[test]
    fn the_room_brings_the_cards_edge_to_the_place_whatever_the_pointer_was_at() {
        // Under: the card's top is a point under the pointer, so the room is what is missing to the edge.
        assert_eq!(room_to(px(44.0), px(23.0), true), px(20.0));
        assert_eq!(room_to(px(44.0), px(40.0), true), px(3.0));
        // A pointer already under the edge asks for no room, and never a negative one.
        assert_eq!(room_to(px(44.0), px(60.0), true), px(0.0));
        // Over: the card's foot is a point over the pointer, so the room is what lies between that and the edge.
        assert_eq!(room_to(px(662.0), px(735.0), false), px(72.0));
        assert_eq!(room_to(px(662.0), px(600.0), false), px(0.0));
    }

    /// Where a card of `width` hung from a pointer at `at` is drawn in a window `window` wide, once `left_by` has brought it back: its left and right side.
    fn drawn(pane: (f32, f32), at: f32, width: f32, window: f32) -> (f32, f32) {
        let origin = (at + 1.0).min(window - width).max(0.0);
        let left = origin - left_by(pane, at, width, window);
        (left, left + width)
    }

    #[test]
    fn a_card_that_would_cross_into_the_next_pane_is_brought_back_into_its_own() {
        // The left pane of two, the right pane of two, and a narrower pane of three: wherever the pointer rests on the head, the card does not pass the pane's right side.
        for (pane, at) in [((8.0, 655.0), 300.0), ((8.0, 655.0), 410.0), ((8.0, 655.0), 560.0), ((665.0, 1312.0), 700.0), ((665.0, 1312.0), 1200.0), ((8.0, 440.0), 150.0)] {
            let (left, right) = drawn(pane, at, 320.0, 1320.0);
            assert!(right <= pane.1 && left >= pane.0, "a pointer at {at} in {pane:?}: the card stands from {left} to {right}");
        }
    }

    #[test]
    fn a_card_that_has_room_in_its_pane_is_not_moved() {
        assert_eq!(left_by((8.0, 655.0), 200.0, 320.0, 1320.0), 0.0);
        assert_eq!(left_by((8.0, 1312.0), 900.0, 320.0, 1320.0), 0.0);
    }

    #[test]
    fn a_pane_too_narrow_for_the_card_keeps_its_left_side_and_loses_the_rest_on_the_right() {
        // A pane of 200 points: no way of drawing a card of 320 keeps it in, and the card is not taken out over the pane on the left either.
        let (left, right) = drawn((100.0, 300.0), 150.0, 320.0, 1320.0);
        assert!(left >= 100.0 && right > 300.0, "{left} to {right}");
        // A pointer at the pane's own side leaves nothing to give.
        assert_eq!(left_by((100.0, 300.0), 100.0, 320.0, 1320.0), 0.0);
    }
}
