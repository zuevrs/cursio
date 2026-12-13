//! Where whatever opens from a control of the bar or from a pane's head stands (`pack_head_and_bar_leftovers_1130`, row 3: b4486, b4489, b4483 and the foot pack's criticism).
//!
//! THE RULE, one for every menu, popover, card and tip that such a control opens: it stands `OPENS_CLEAR` (4) clear of the HOLDER of the control, on the side of the panes. The holder is what the
//! eye takes for the control's own shape: the capsule round it where it stands in one, else the control itself. Along the top the thing hangs under the holder and at the foot it rises over it,
//! so it never lies over the control or over the row's other tools. Rex Beta's hold menu stands 4 under its button (0x1000bf9f0).
//!
//! Before it, each kind of thing opened from a number of its own, none of them measured from what the eye saw (the numbers are of a Glass bar along the top, a row of 46 whose capsules end at 40):
//! a menu of the bar 2 under a button of 28 counted from the row's middle (39: on the capsule's last row), the menu of a head at the pointer (27: the middle of the tools, over their lower half),
//! the cards of the Sessions, the eye and the update 8 under the ROW (54), the schedules 4 under it (50), the menu of a mark 4 over its foot (42); at the foot a menu 3 over the capsule and a card 16.
//! `bar_menu_top` and `card_rises_from` are now the one place that says it, and every site asks them; the pure part is below with its tests.

use super::*;
use crate::design::{self, rhythm};

/// How far clear of its holder what a control opens stands, in design points: the room Rex Beta leaves between a button and the menu that it holds (0x1000bf9f0, 4 under).
pub(super) const OPENS_CLEAR: f32 = 4.0;

/// Which way the panes lie from a holder: under it where the bar is along the top (and in the head of a pane), over it where the bar stands at the foot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Toward {
    Below,
    Above,
}

/// What a control is held in, as the eye sees it, in design points from the window's top: the capsule round it where it stands in one, else the control's own box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Holder {
    pub top: f32,
    pub bottom: f32,
}

impl Holder {
    /// A holder `thick` tall with its middle on the line `middle`: every control of a row stands on one centre line, whatever its holder's thickness.
    pub(super) fn centred(middle: f32, thick: f32) -> Holder {
        Holder { top: middle - thick / 2.0, bottom: middle + thick / 2.0 }
    }

    /// The edge of what opens that is nearest the holder, in design points from the window's top: its top edge under the holder, its bottom edge over it.
    pub(super) fn opens_at(self, toward: Toward) -> f32 {
        match toward {
            Toward::Below => self.bottom + OPENS_CLEAR,
            Toward::Above => self.top - OPENS_CLEAR,
        }
    }
}

/// How far over the window's bottom edge the lower edge of what opens from the bar at the foot stands, in design points: the holder, `thick` tall, is in the middle of a row `row` tall that
/// stands on the window's foot, so the thing is `OPENS_CLEAR` over the holder's top.
pub(super) fn rise_from_foot(row: f32, thick: f32) -> f32 {
    // Measured down from the window's foot, which is the line 0: the row is the stretch above it, so its middle is at -row/2.
    -Holder::centred(-row / 2.0, thick).opens_at(Toward::Above)
}

/// Where whatever opens from the tools of the head of the card at `card` (design points) begins, in real points from the window's top: `OPENS_CLEAR` under the tools, which stand on the middle of the head's band.
pub(super) fn head_edge(card: crate::layout::Rect) -> gpui_kit::Pixels {
    let middle = card.y + one_row::PANE_EDGE + design::pane_head().height / 2.0;
    crate::scale::px(Holder::centred(middle, rhythm::PLATE_DISC).opens_at(Toward::Below))
}

/// Where whatever opens from the tools of a head begins under the top row: `OPENS_CLEAR` under the tools' own 24, which stand on the middle of the head's band (`one_surface::head_middle`).
pub(super) fn head_menu_top() -> f32 {
    Holder::centred(one_surface::head_middle(), rhythm::PLATE_DISC).opens_at(Toward::Below)
}

/// Where the head of the card at `card` stands and where a tip of its tools begins under them, in design points from the window's top: the head's first and last line, and the line under the tools
/// that a menu of the head begins at too (`head_edge`).
pub(super) fn head_lines(card: crate::layout::Rect) -> (f32, f32, f32) {
    let (top, height) = (card.y + one_row::PANE_EDGE, design::pane_head().height);
    (top, top + height, Holder::centred(top + height / 2.0, rhythm::PLATE_DISC).opens_at(Toward::Below))
}

/// The row that the head of the card at `card` is for the tips of its tools, in real points: the head's band across the card (`head_lines`). A head that is not in the window's top row has no row of
/// the window to stand in, and the tip of its tools stood at their sides, over the tools next to them.
pub(super) fn head_tip_row(card: crate::layout::Rect) -> widgets::BarRow {
    let (top, bottom, line) = head_lines(card);
    widgets::BarRow {
        top: crate::scale::lens(top),
        bottom: crate::scale::lens(bottom),
        from: crate::scale::lens(card.x),
        to: crate::scale::lens(card.right()),
        below: true,
        line: crate::scale::lens(line),
    }
}

impl Workspace {
    /// Whether the heads of the panes are the window's top row in this frame, and no bar's row is: a window in one row (the list put away, Zen), or the bar's buttons standing over the head of the
    /// card at the window's right edge (the list at the left). A bar at the foot leaves the top to the heads too, but it has its own row, and what it opens rises from there (`card_rises_from`).
    pub(super) fn heads_are_the_row_now(&self) -> bool {
        self.bar_over_the_heads() || self.sidebar.one_row.frame.borrow().as_ref().is_some_and(|row| !row.bare)
    }

    /// How thick what holds the controls of the top row is: the capsules' where the buttons stand in them (a bar along the top, the Files card's head under the bar's buttons) and a tool's own box
    /// where they stand bare in a head (`rhythm::PLATE_DISC`, the size of every tool of a head).
    pub(super) fn holder_thick(&self) -> f32 {
        let in_capsules = !self.heads_are_the_row_now() || (self.bar_over_the_heads() && self.right_buttons_in_capsules());
        if in_capsules { self.capsule_height() } else { rhythm::PLATE_DISC }
    }

    /// Where whatever opens from the bar's buttons, or from the tools of the first head where the heads are the top row, begins when the bar is along the top: its top edge, `OPENS_CLEAR` under
    /// the holder, in design points from the window's top. A button stands in the middle of the bar's row, whatever its height is (46 with the strip in it, 42 without).
    pub(super) fn bar_menu_top(&self) -> f32 {
        let middle = if self.heads_are_the_row_now() { one_surface::head_middle() } else { self.row_of_the_bar() / 2.0 };
        Holder::centred(middle, self.holder_thick()).opens_at(Toward::Below)
    }

    /// `card` set where whatever opens from the bar stands: its top edge `bar_menu_top` under the bar along the top, its lower edge `card_rises_from` over the window's foot where the bar is
    /// there. Every card that comes by itself (the update's, what is new, the moved keys, the notices) and every list that a button of the bar opens takes its place from here, so that none
    /// is left at the window's top right while the bar it speaks of stands at the foot.
    pub(super) fn hung_from_the_bar<E: Styled>(&self, card: E) -> E {
        match self.card_rises_from() {
            Some(rise) => card.bottom(px(rise)),
            None => card.top(px(self.bar_menu_top())),
        }
    }

    /// Tells the window's tips where the rows are that their elements may stand in, once in each frame (`widgets::BarRow`): the bar's row along the top, or the heads of the panes that are the top row;
    /// the bar's row at the foot, and the head of every card that has its own (`head_tip_row`). A tip of what stands in a row begins `OPENS_CLEAR` clear of that row's holders on the side of the panes, as a menu of it does, wherever the button is across.
    pub(super) fn note_bar_rows(&self, window: &Window) {
        let (width, height) = (f32::from(window.viewport_size().width), f32::from(window.viewport_size().height));
        let design_width = crate::scale::design(width);
        let edges = self.list_edges(design_width);
        let (from, to) = (crate::scale::lens(edges.left), width - crate::scale::lens(edges.right));
        let mut rows = Vec::new();
        if !self.zen_on() {
            // The top row is the bar's where one is there, and the first head's band where the heads are the row: a bar at the foot leaves the top to them.
            let heads = self.heads_are_the_row_now() || self.bar_at_foot();
            let (bottom, line) = if heads { (design::GLASS_GUTTER + one_row::PANE_EDGE + design::pane_head().height, head_menu_top()) } else { (self.row_of_the_bar(), self.bar_menu_top()) };
            rows.push(widgets::BarRow { top: 0.0, bottom: crate::scale::lens(bottom), from, to, below: true, line: crate::scale::lens(line) });
        }
        if let Some(rise) = self.card_rises_from() {
            rows.push(widgets::BarRow { top: height - crate::scale::lens(foot_row()), bottom: height, from: 0.0, to: width, below: false, line: height - crate::scale::lens(rise) });
        }
        // The head of every card that keeps its head in the card is a row of its own, after the window's: a tip of a tool in a head lower in the window stands under the tool and never at its side.
        for (id, card) in &self.layout.panes {
            if self.head_in_card(*id, *card) > 0.0 {
                rows.push(head_tip_row(*card));
            }
        }
        widgets::note_bar_rows(window, rows);
    }

    /// Where the menu that a head's own button opens stands when the pointer is at `at` (real points), for the head of the pane `id`: its upper left corner under the tools of that head, as far
    /// under them as a menu of the bar is under its capsule. The pointer says only how far along the head the button is: a button is pressed anywhere on its 24 points, and a menu that began at the
    /// pointer lay over the button's own lower half (b4486). A pane that is not laid out (it is in no card of this frame) keeps the pointer's place.
    pub(super) fn head_menu_at(&self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>) -> gpui_kit::Point<gpui_kit::Pixels> {
        match self.layout.panes.iter().find(|(pane, _)| *pane == id) {
            Some((_, card)) => gpui_kit::point(at.x, head_edge(*card)),
            None => at,
        }
    }

    /// The near edge of a card that hangs from the bar's controls, in real points from the window's top, for a card that GPUI sets from the pointer and that is padded to it (`strip_card::hung`):
    /// where `hung_from_the_bar` puts one that is laid out by hand, under the capsule along the top and over it at the foot.
    pub(super) fn bar_card_edge(&self, window: &Window) -> gpui_kit::Pixels {
        match self.card_rises_from() {
            Some(rise) => window.viewport_size().height - crate::scale::px(rise),
            None => crate::scale::px(self.bar_menu_top()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_opens_stands_four_clear_of_its_holder_on_the_side_of_the_panes() {
        // A capsule of 34 in a row of 46 (a bar along the top): its foot is at 40, so the menu's top is at 44.
        let capsule = Holder::centred(23.0, 34.0);
        assert_eq!((capsule.top, capsule.bottom), (6.0, 40.0));
        assert_eq!(capsule.opens_at(Toward::Below), 40.0 + OPENS_CLEAR);
        // At the foot the thing's lower edge is clear of the holder's top by as much.
        assert_eq!(capsule.opens_at(Toward::Above), 6.0 - OPENS_CLEAR);
        // The tools of a head (24, on the middle of the head's band at 27): the menu under them is at 43, whatever the pointer said.
        assert_eq!(Holder::centred(27.0, 24.0).opens_at(Toward::Below), 39.0 + OPENS_CLEAR);
    }

    #[test]
    fn at_the_foot_the_thing_rises_over_the_top_of_the_holder_by_the_same_room() {
        // A row of 42 on the window's foot and a capsule of 26 in it: the capsule's top is 34 over the foot.
        assert_eq!(rise_from_foot(42.0, 26.0), 34.0 + OPENS_CLEAR);
        // The same sum read from the top of a window 700 tall: the holder's top is at 666, the thing's lower edge at 662, which is 38 over the foot.
        let top = Holder::centred(700.0 - 21.0, 26.0).opens_at(Toward::Above);
        assert_eq!(700.0 - top, rise_from_foot(42.0, 26.0));
    }

    #[test]
    fn a_thicker_holder_pushes_the_thing_further_and_a_thinner_one_draws_it_nearer_but_never_over_the_holder() {
        for thick in [24.0, 26.0, 32.0, 34.0] {
            let holder = Holder::centred(23.0, thick);
            assert!(holder.opens_at(Toward::Below) >= holder.bottom + OPENS_CLEAR - 1e-4, "{thick}: a menu under the holder");
            assert!(holder.opens_at(Toward::Above) <= holder.top - OPENS_CLEAR + 1e-4, "{thick}: a menu over the holder");
            assert!(rise_from_foot(42.0, thick) - 21.0 - thick / 2.0 >= OPENS_CLEAR - 1e-4, "{thick}: a thing that rises from the foot");
        }
    }
}
