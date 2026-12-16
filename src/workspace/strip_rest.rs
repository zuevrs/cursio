//! The strip's end rests on a whole tab (`tabs::rest`). The cells of a crowd are made with the room of a Manager's helpers kept back, and a view that is past them has that room to spare: the
//! strip scrolled to its end began on the empty tail of a cell. Where the view at the end would begin inside a chip, the strip leaves the room that is missing free after its last chip (a child
//! of its row with no width of its own to draw), so that its end is the left edge of a chip; and a strip that settles is put on the left edge of a chip with the tab in front whole in the view.
//! Both are read from where the last frame put the chips, in the window's own points. No tab changes its width for it, and a strip of plain tabs, whose view begins on a cell by itself, has no room left free.

use super::*;

/// What the strip keeps from one frame to the next of the room it leaves free after its last chip.
#[derive(Default)]
pub(super) struct StripRest {
    /// How many chips the strip drew in the last frame, not counting the free room: the children of its row that are tabs, folds and helpers' chips and the pictures of the ones that were just closed.
    kids: Cell<usize>,
    /// The room the strip left free after its last chip in the last frame, in the window's own points (0 for none).
    tail: Cell<f32>,
    /// Where the last chip ended and how wide the view was when the strip was last read. The room is made again only when both stand still: a chip that comes or goes narrows over a moment, a
    /// window that is dragged wider or narrower changes the view with every frame, and the end of the strip would be a different chip's edge from frame to frame.
    end: Cell<f32>,
    view: Cell<f32>,
}

impl StripRest {
    /// The strip drew `kids` chips.
    pub(super) fn drawn(&self, kids: usize) {
        self.kids.set(kids);
    }

    /// The strip drew no chips (the tabs are in the list at the side): there is nothing to keep.
    pub(super) fn none(&self) {
        self.kids.set(0);
        self.tail.set(0.0);
        self.end.set(0.0);
        self.view.set(0.0);
    }

    /// The room the last frame left free after the last chip, in the window's own points.
    pub(super) fn free(&self) -> f32 {
        self.tail.get()
    }
}

impl Workspace {
    /// Where the chips of the strip stood in the last frame, each from the left edge of the first. The boxes are where the layout put them, without the scroll (as `strip_cut` reads them).
    fn strip_spans(&self) -> Vec<tabs::rest::Span> {
        let Some(first) = self.tab_scroll.bounds_for_item(0) else { return Vec::new() };
        let origin = f32::from(first.origin.x);
        (0..self.strip_rest.kids.get())
            .map_while(|ix| self.tab_scroll.bounds_for_item(ix))
            .map(|chip| tabs::rest::Span { left: f32::from(chip.origin.x) - origin, right: f32::from(chip.origin.x + chip.size.width) - origin })
            .collect()
    }

    /// How wide the strip's view is, in the window's own points: its box less the room it keeps past its tabs while they fit (`strip_shadow_room_real`).
    fn strip_view(&self) -> f32 {
        f32::from(self.tab_scroll.bounds().size.width) - 2.0 * self.strip_shadow_room_real()
    }

    /// The place among the strip's children of the chip that stands for the tab at `ix`: the chips of the pinned tabs are in a row of their own.
    fn strip_slot(&self, ix: usize) -> Option<usize> {
        let pinned = self.tabs.iter().take_while(|tab| tab.pinned).count();
        tabs::slot_of(&self.strip_items(), ix)?.checked_sub(pinned)
    }

    /// Where the chip of the tab at `ix` stands among the strip's items, and how wide it was drawn in the last frame, in design points: what a close by the mouse holds for the tab that slides into
    /// its place (`strip_hold::Slid`). None where the chip was not drawn.
    pub(super) fn chip_place(&self, ix: usize) -> Option<(usize, f32)> {
        let at = tabs::slot_of(&self.strip_items(), ix)?;
        let bounds = self.tab_scroll.bounds_for_item(self.strip_slot(ix)?)?;
        let width = crate::scale::design(f32::from(bounds.size.width));
        (width > 0.0).then_some((at, width))
    }

    /// The room the strip leaves free after its last chip in the frame that is made now, in the window's own points (`tabs::rest::free_end`). It is made again only when the chips and the
    /// view stand still, and kept as it was while they move. When it changes the strip is put at its place again, which is the edge of a chip at the new end.
    pub(super) fn strip_free_end(&self) -> f32 {
        let rest = &self.strip_rest;
        let spans = self.strip_spans();
        let (end, view) = (spans.iter().map(|chip| chip.right).fold(0.0, f32::max), self.strip_view());
        let moving = (end - rest.end.get()).abs() > 0.5 || (view - rest.view.get()).abs() > 0.5;
        rest.end.set(end);
        rest.view.set(view);
        if moving {
            return rest.tail.get();
        }
        let tail = tabs::rest::free_end(&spans, view);
        if (tail - rest.tail.get()).abs() > 0.5 {
            rest.tail.set(tail);
            self.put_strip_at_rest(&spans, (end + tail - view).max(0.0), view);
        }
        rest.tail.get()
    }

    /// The strip has settled: it is put on the left edge of a chip, with the tab in front whole in the view where that can be (`tabs::rest::rest_at`).
    pub(super) fn rest_strip(&self) {
        let (spans, view) = (self.strip_spans(), self.strip_view());
        self.put_strip_at_rest(&spans, f32::from(self.tab_scroll.max_offset().x), view);
    }

    /// The strip is put at the place that `tabs::rest::rest_at` gives, where it scrolls by `most` points in all. A strip that does not scroll is left where it is.
    fn put_strip_at_rest(&self, spans: &[tabs::rest::Span], most: f32, view: f32) {
        if spans.len() < 2 || most <= tabs::rest::SCROLLS {
            return;
        }
        let at = -f32::from(self.tab_scroll.offset().x);
        let to = tabs::rest::rest_at(spans, most, view, at, self.strip_slot(self.active));
        if (to - at).abs() > 0.5 {
            self.tab_scroll.set_offset(gpui_kit::point(gpui_kit::px(-to), gpui_kit::px(0.0)));
        }
    }

    /// The child of the strip to bring into view for the chip at `slot` of its row: the room that the strip leaves free after the chip when it is the last of the row (`last`), so that the
    /// strip comes to rest on a whole tab and not with the last chip against its edge, and the chip itself otherwise.
    pub(super) fn strip_target(&self, slot: usize, last: bool) -> usize {
        if last && self.strip_rest.free() > 0.0 { slot + 1 } else { slot }
    }
}
