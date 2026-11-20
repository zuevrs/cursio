//! The bar when it is the whole of the card's one row (`field::Shape::OneRow`): where it puts its controls and the text, and what it
//! tells the card of what it measured. The plan of which chips stand is `slots::one_row`; this is the element's side of it.

use super::*;

impl Bar {
    /// Writes what this frame measured, and asks for another frame where it is not what the last one measured: the card decided its shape
    /// from the last one's widths, so a width that changed (a model that was renamed, a pane that was dragged) may change the shape, and a
    /// window that has nothing else to draw would keep the old one until it was touched.
    pub(super) fn remember(&self, now: Measured, window: &mut Window) {
        let changed = match self.seen.borrow().as_ref() {
            Some(before) => !before.same_as(&now),
            None => true,
        };
        if changed {
            *self.seen.borrow_mut() = Some(now);
            window.request_animation_frame();
        }
    }

    /// Puts the controls of the one row: the `+` at the left edge, `field::PLUS_INSET` in from it, the controls from the right edge (where the send
    /// is), `field::SEND_INSET` in from it, and the text between them, as high as the row, with all the room that is left. A Thread that cannot attach has no `+`, and its text stands at
    /// the left edge. The Tab key visits the controls in the order that they are put in, and the text is put first, as it was when it stood over the
    /// bar: the field, then the `+`, then the chips.
    pub(super) fn place_one_row(
        &mut self,
        plan: &Plan,
        bounds: Bounds<Pixels>,
        sizes: &mut [gpui_kit::Size<Pixels>],
        slots: &[Slot],
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<usize> {
        let factor = crate::scale::factor();
        let at = |slot: Slot| slots.iter().position(|&known| known == slot);
        let gap = gpui_kit::px(GAP * factor);
        let row_height = gpui_kit::px(crate::scale::lens(field::ONE_ROW));
        let zero = gpui_kit::px(0.0);
        let left = bounds.origin.x;
        // The `+` is laid out from the left edge and the text begins after it and the gap that follows it; the other controls are laid out from the
        // right edge, the last of them `field::SEND_INSET` in from it (as the `+` is in from the left one, his A1037g), and what is left between them and the text's own edge is the text's.
        let mut end = left + bounds.size.width - gpui_kit::px(field::SEND_INSET * factor);
        let mut plus = None;
        let mut text_at = left;
        let mut right = Vec::new();
        for &slot in plan.rows.first().into_iter().flatten().rev() {
            let width = at(slot).map_or(zero, |ix| sizes[ix].width);
            if slot == Slot::Attach {
                let x = left + gpui_kit::px(field::PLUS_INSET * factor);
                plus = Some(x);
                text_at = x + width + gap;
                continue;
            }
            end -= width;
            right.push((slot, end));
            end -= gap;
        }
        let room = if right.is_empty() { left + bounds.size.width - text_at } else { end - text_at };
        let mut placed = Vec::new();
        let mut put = |slot: Slot, x: Pixels, entries: &mut Vec<Entry>, sizes: &[gpui_kit::Size<Pixels>], window: &mut Window, cx: &mut App| {
            let Some(ix) = at(slot) else { return };
            let origin = point(x, bounds.origin.y + (row_height - sizes[ix].height) / 2.0);
            entries[ix].element.prepaint_at(origin, window, cx);
            placed.push(ix);
        };
        if let Some(ix) = at(Slot::Text) {
            let room = size(AvailableSpace::Definite(room.max(zero)), AvailableSpace::Definite(row_height));
            sizes[ix] = self.entries[ix].element.layout_as_root(room, window, cx);
            put(Slot::Text, text_at, &mut self.entries, sizes, window, cx);
        }
        if let Some(x) = plus {
            put(Slot::Attach, x, &mut self.entries, sizes, window, cx);
        }
        for (slot, x) in right.into_iter().rev() {
            put(slot, x, &mut self.entries, sizes, window, cx);
        }
        placed
    }
}
