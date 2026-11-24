//! Where a pane that is carried to the strip or to the list puts its tab. The pane's header is carried over the chips of the strip or the rows of the list: over a tab that it may join the tab is lit
//! and a drop puts the pane into it, as it always did; anywhere else on the row (between two tabs, before the first, after the last, on the plus or the free end, on a heading or the room under the
//! rows of the list) it would have a tab of its own, and the place says where: a line in the gap of the strip, a gap held open in the list. The drop puts the new tab there. ONE function answers
//! where the pointer is for both rows (`tabs::pane_drop`, from the pointer and the boxes of the chips or rows that the last frame drew); the line and the gap are drawn from its answer, and so is the drop.

use super::*;
use crate::design;
use crate::tabs::{self, PaneDrop};

/// How high the gap is that the list holds open at the place where a carried pane would put its tab, in points: the line of the place stands in the middle of it.
pub(super) const GAP: f32 = design::rhythm::BETWEEN_THINGS;

/// Which row of tabs a place is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Row {
    Strip,
    List,
}

/// The place that a pane that is carried would put its tab in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub row: Row,
    /// The place in the order of the row: the number of the chips or rows it stands before, and their number for the end of the row.
    pub boundary: usize,
    /// The place among the tabs: the number of the tab it stands before, and the number of the tabs for the end.
    pub tab: usize,
}

/// What the pointer is over while a pane is carried, as far as the strip and the list say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spot {
    /// A tab that the pane may join (or its own): the drop is that tab's, and no place is shown.
    On,
    /// A place between tabs.
    At(Place),
    /// Neither row of tabs: no place.
    Away,
}

/// A chip of the strip as the last frame drew it: which child of the strip it is (the places that ghosts of closed tabs take count), which item of the strip's, and the first tab it stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Chip {
    pub slot: usize,
    pub item: usize,
    pub tab: usize,
}

/// The rows of the list as the last frame laid them out, along the list's content from its top, in points: the tab of each row, where it begins and where it ends (the lines of its panes under it are
/// part of it), and the stretch of the content that is this computer's, where a place may be.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Rows {
    pub rows: Vec<(usize, f32, f32)>,
    pub block: (f32, f32),
}

/// What the window keeps of the place of a carried pane: where it is now, and what the last frame drew of the strip and the list, which is what the pointer is told from. The bar and the list are
/// drawn from `&self`, so what they write here is in cells.
#[derive(Default)]
pub(super) struct PanePlace {
    at: Cell<Option<Place>>,
    chips: std::cell::RefCell<Vec<Chip>>,
    rows: std::cell::RefCell<Rows>,
}

impl PanePlace {
    #[cfg(test)]
    pub(super) fn get(&self) -> Option<Place> {
        self.at.get()
    }

    /// Whether the place changed.
    pub(super) fn set(&self, place: Option<Place>) -> bool {
        self.at.replace(place) != place
    }

    pub(super) fn note_chips(&self, chips: Vec<Chip>) {
        *self.chips.borrow_mut() = chips;
    }

    pub(super) fn note_rows(&self, rows: Rows) {
        *self.rows.borrow_mut() = rows;
    }

    /// The item of the strip that the line stands by and whether it stands after it (at the end of the row), when the place is in the strip.
    pub(super) fn strip_line(&self) -> Option<(usize, bool)> {
        let place = self.at.get().filter(|place| place.row == Row::Strip)?;
        let chips = self.chips.borrow();
        match chips.get(place.boundary) {
            Some(chip) => Some((chip.item, false)),
            None => chips.last().filter(|_| place.boundary == chips.len()).map(|chip| (chip.item, true)),
        }
    }

    /// The row of the list that the gap is held open before (their number for the end of the list), when the place is in the list.
    pub(super) fn list_gap(&self) -> Option<usize> {
        self.at.get().filter(|place| place.row == Row::List).map(|place| place.boundary)
    }

    /// Which child of the strip the chip of the tab at `ix` was in the last frame, when it had one: a pinned tab, one that a folded chip holds and one in a row that was cut short have none.
    pub(super) fn chip_slot(&self, ix: usize) -> Option<usize> {
        self.chips.borrow().iter().find(|chip| chip.tab == ix).map(|chip| chip.slot)
    }
}

impl Workspace {
    /// What the pointer at `position` (the window's own points) is over, from what the last frame drew: the strip's chips when the pointer is in the row of the strip, the list's rows when it is in the
    /// list that stands in the layout. One function of the pointer and the boxes, `tabs::pane_drop`, answers for both.
    pub(super) fn pane_spot(&self, position: gpui_kit::Point<gpui_kit::Pixels>, window: &Window) -> Spot {
        let design = |real: gpui_kit::Pixels| crate::scale::design(f32::from(real));
        if self.in_strip_row(position) {
            let chips = self.pane_place.chips.borrow();
            // The scroll lays the chips out as if it stood at its start: where they are on the screen is where they are laid out, moved by how far it was scrolled.
            let slid = self.tab_scroll.offset().x;
            let spans: Option<Vec<(f32, f32)>> = chips
                .iter()
                .map(|chip| {
                    let bounds = self.tab_scroll.bounds_for_item(chip.slot)?;
                    Some((design(bounds.origin.x + slid), design(bounds.origin.x + bounds.size.width + slid)))
                })
                .collect();
            if let Some(spans) = spans.filter(|spans| !spans.is_empty()) {
                return match tabs::pane_drop(design(position.x), &spans) {
                    PaneDrop::On(_) => Spot::On,
                    PaneDrop::At(boundary) => {
                        Spot::At(Place { row: Row::Strip, boundary, tab: chips.get(boundary).map_or(self.tabs.len(), |chip| chip.tab) })
                    }
                };
            }
        }
        // The list is what the layout has only while it has a width, and what it drew last is no news of a list that is not there.
        let list = self.sidebar.scroll.bounds();
        if self.side_width(f32::from(crate::scale::viewport(window).width)) <= 0.0 || !list.contains(&position) {
            return Spot::Away;
        }
        let rows = self.pane_place.rows.borrow();
        let along = design(position.y - list.origin.y - self.sidebar.scroll.offset().y);
        if rows.rows.is_empty() || along < rows.block.0 || along >= rows.block.1 {
            return Spot::Away;
        }
        let spans: Vec<(f32, f32)> = rows.rows.iter().map(|&(_, top, bottom)| (top, bottom)).collect();
        match tabs::pane_drop(along, &spans) {
            PaneDrop::On(_) => Spot::On,
            PaneDrop::At(boundary) => Spot::At(Place { row: Row::List, boundary, tab: rows.rows.get(boundary).map_or(self.tabs.len(), |row| row.0) }),
        }
    }

    /// A pane that is carried is at `position`: the place it would put its tab in is where the strip's line or the list's gap is drawn. Only a pane that would have a tab of its own has one.
    pub(super) fn pane_over_rows(&mut self, position: gpui_kit::Point<gpui_kit::Pixels>, window: &Window, cx: &mut Context<Self>) {
        let place = match self.pane_spot(position, window) {
            Spot::At(place) if self.pane_would_break_out() => Some(place),
            _ => None,
        };
        if self.pane_place.set(place) {
            cx.notify();
        }
    }

    /// Nothing is carried, so no place is shown. Whether one was.
    pub(super) fn forget_pane_place(&self) -> bool {
        self.carrying.is_none() && self.pane_place.set(None)
    }

    /// A pane is let go between two tabs, before the first or after the last on the row of the strip or of the list: it has a tab of its own, and the tab stands in that place.
    pub(super) fn drop_pane_between(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let place = self.pane_spot(window.mouse_position(), window);
        self.pane_place.set(None);
        if let Spot::At(place) = place {
            self.break_pane_out_at(id, place.tab, window, cx);
        }
    }

    /// A pane is let go on the plus or on the free end of the strip, or on the plus of the list's foot: it has a tab of its own, and the tab stands after the last, which is the place that the row gives a
    /// pointer there (and where the row cannot say it, the end).
    pub(super) fn drop_pane_on_plus(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let at = match self.pane_spot(window.mouse_position(), window) {
            Spot::At(place) => place.tab,
            _ => self.tabs.len(),
        };
        self.pane_place.set(None);
        self.break_pane_out_at(id, at, window, cx);
    }

    /// The line that says where a carried pane would put its tab, in the gap before a chip of `height` points (or after the last chip: `after`). It stands outside the chip and takes no room, so the gap between two
    /// chips stays what `tabs::GAP` makes it, as the line between two tabs does (`tab_divider`).
    pub(super) fn place_line(theme: &Theme, height: f32, after: bool) -> gpui_kit::Div {
        let line = div()
            .absolute()
            .top(px(design::PLACE_LINE_INSET))
            .h(px(height - 2.0 * design::PLACE_LINE_INSET))
            .w(px(design::PLACE_LINE))
            .bg(design::place_line(theme));
        let outside = px(-(tabs::GAP + design::PLACE_LINE) / 2.0);
        probe::named(if after { line.right(outside) } else { line.left(outside) }, || "tab-place-line".to_string())
    }

    /// The gap that the list holds open where a carried pane would put its tab: `GAP` points high, with the line of the place in the middle of it.
    pub(super) fn place_gap(theme: &Theme) -> gpui_kit::AnyElement {
        probe::named(
            div().w_full().h(px(GAP)).flex_none().relative().child(
                div()
                    .absolute()
                    .left(px(super::sidebar::SIDE))
                    .right(px(super::sidebar::SIDE))
                    .top(px((GAP - design::PLACE_LINE) / 2.0))
                    .h(px(design::PLACE_LINE))
                    .bg(design::place_line(theme)),
            ),
            || "side-place-gap".to_string(),
        )
        .into_any_element()
    }
}
