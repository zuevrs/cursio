//! The card of a tab of the strip, hung from the chip and not from the pointer (b3989). GPUI sets a tooltip a point under the pointer and flips it above the pointer where it does not fit, and the pointer rests
//! on the middle of a chip, so the card's edge lay across the labels of the chips beside. The card is the same card, set in room on the side of it that the pointer is on: as much as brings the
//! card's edge `TIP_BESIDE` from the chip (the chip's foot, or its head where the strip stands at the window's foot, `bar_at_foot`), which is the room that the card of a control has from it everywhere else.
//! That room is part of the box that GPUI keeps the card open for while the pointer is in it, and it lies over the chips beside this one, so a card hung this way draws nothing while the pointer is on the
//! row of the chips and not on its own chip: the card of the chip that the pointer has gone to comes in its place.

use super::*;
use crate::widgets::TIP_BESIDE;
use gpui_kit::{AnyView, App, Bounds, Pixels, Point};

/// A card of the strip as it hangs: the card, and what it needs to know of its chip to give way to the chip beside.
struct Hung {
    card: AnyView,
    strip: ScrollHandle,
    slot: usize,
    /// Whether the card hangs under the strip (the strip is at the top) and not over it (the strip is at the foot).
    under: bool,
    /// The room on the pointer's side of the card that brings its edge to the chip's edge and `TIP_BESIDE` past it.
    room: Pixels,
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
        drawn_at(&self.strip, self.slot).is_some_and(|chip| {
            let in_the_row = if self.under { pointer.y < chip.bottom() } else { pointer.y > chip.top() };
            in_the_row && !chip.contains(&pointer)
        })
    }
}

impl Render for Hung {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (under, room) = (self.under, self.room);
        let beside = self.beside(window.mouse_position());
        div().when(!beside, |this| this.when(under, |this| this.pt(room)).when(!under, |this| this.pb(room)).child(self.card.clone()))
    }
}

/// `card`, what makes the card of the chip that stands at `slot` of the strip's row (`strip`, the `tab_scroll`), as what makes it hang from the chip; `under` is where the card goes (`!bar_at_foot`).
/// A chip of the pinned row has no slot in the scrolling one, and keeps its card where GPUI sets it.
pub(super) fn hung(
    strip: ScrollHandle,
    card: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
    slot: Option<usize>,
    under: bool,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        let view = card(window, cx);
        let Some((slot, chip)) = slot.and_then(|slot| drawn_at(&strip, slot).map(|chip| (slot, chip))) else {
            return view;
        };
        let hang = crate::scale::px(TIP_BESIDE);
        let pointer = window.mouse_position().y;
        let room = if under { chip.bottom() + hang - (pointer + gpui_kit::px(1.0)) } else { pointer - gpui_kit::px(1.0) - (chip.top() - hang) };
        cx.new(|_| Hung { card: view, strip: strip.clone(), slot, under, room: room.max(gpui_kit::px(0.0)) }).into()
    }
}
