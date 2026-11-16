//! Where the first menu stands sideways: inside the PANE that holds the Thread, at every width of a pane from 300 points up and whatever the window
//! has beyond the pane (`build43_effort_in_menu`; r86 of 2026-10-25 found the card of the levels 21 points over a pane's right edge, and the rule
//! then was the window's, which is wider than the pane by the rail, the panel and the margin that the app puts beside it).
//!
//! The menu opens over the model's chip, which stands a little way in from the pane's left edge, and with the slider in it the panel is 296 points
//! wide: a pane of less than some 350 has no room for it from the chip rightwards. The library's rule (`snap_to_window_with_margin`) is the
//! window's edge, and that is the pane's only where the pane has the window to itself, so the pane's own span is what is asked
//! (`Marks::pane_span`) and the menu is moved sideways, in the same frame it is laid out in, to stand inside it.
//!
//! The move is made as the library's own is, an offset of everything that is drawn and placed from the menu's root (`with_element_offset`): its
//! hitboxes and the boxes a script is told ride with it, and it lags no frame behind the layout (a measure of the last frame would show the menu
//! where it was for one frame).
//!
//! And it stays where it first stood, for as long as it is open (`keep`): the library holds the menu at its chip's left edge, and the chip is as wide as the words
//! of the model and of the level it shows, so a handle that walks the effort from one level to another moved the chip, and the whole menu with it, by the
//! difference of two words (the owner's A933i).

use gpui_kit::{AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Window};
use std::{cell::Cell, rc::Rc};

/// How far to move a menu whose left and right edge are `menu` (real points from the left of the window) to stand inside `pane`, keeping `edge`
/// from the pane's edges where the pane has room for that. A pane that is little wider than the menu shares what is left over between both sides
/// (the margin is smaller there), and a pane that is narrower has the menu's left edge at its own, where the labels of the rows are: no place is
/// inside such a pane, and the one that shows the words is kept. A menu that is inside already is not moved.
pub fn shift(menu: (f32, f32), pane: (f32, f32), edge: f32) -> f32 {
    let width = menu.1 - menu.0;
    let edge = edge.min(((pane.1 - pane.0 - width) / 2.0).max(0.0));
    let (lowest, highest) = (pane.0 + edge, pane.1 - edge - width);
    if highest < lowest {
        return (pane.0 - menu.0).round();
    }
    (menu.0.clamp(lowest, highest) - menu.0).round()
}

/// Where a menu first stood sideways while it has been open: the pane it stood in, how wide it was and where its left edge was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stood {
    pane: (f32, f32),
    width: f32,
    left: f32,
}

/// What a menu remembers of where it first stood, for as long as it is open (`Inside::keeping`): nothing before its first frame.
pub type Kept = Rc<Cell<Option<Stood>>>;

/// How far to move a menu whose left and right edge are `menu` to stand inside `pane` (`shift`), the first time it is looked at, and after that how far to move it to stand where it
/// stood then (`stood`): the library puts a menu at its chip's left edge, and the chip of the model is as wide as the words it shows, so the levels of an effort that are worded
/// longer or shorter than each other moved the chip's left edge, and the menu with it, while the handle walked from one stop to the next (the owner's A933i: «вся форма
/// сдвигается»). A menu that is in another pane, or is not as wide, is a new look and stands where `shift` puts it. The new `Stood` is where the menu stands now.
pub fn keep(menu: (f32, f32), pane: (f32, f32), edge: f32, stood: Option<Stood>) -> (f32, Stood) {
    let width = menu.1 - menu.0;
    if let Some(stood) = stood.filter(|stood| stood.pane == pane && (stood.width - width).abs() < 0.5) {
        return (stood.left - menu.0, stood);
    }
    let moved = shift(menu, pane, edge);
    (moved, Stood { pane, width, left: menu.0 + moved })
}

/// The menu, kept inside `pane` (none before a frame has drawn the pane: the window's own rule stands then).
pub struct Inside {
    pane: Option<(f32, f32)>,
    edge: f32,
    kept: Option<Kept>,
    child: Option<AnyElement>,
}

impl Inside {
    pub fn new(pane: Option<(f32, f32)>, edge: f32, child: impl IntoElement) -> Self {
        Inside { pane, edge, kept: None, child: Some(child.into_any_element()) }
    }

    /// The menu stands where it first stood while `kept` says so (`keep`), whatever its chip does after that.
    pub fn keeping(mut self, kept: Kept) -> Self {
        self.kept = Some(kept);
        self
    }
}

impl IntoElement for Inside {
    type Element = Inside;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Inside {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("the menu is laid out once in a frame");
        (child.request_layout(window, cx), child)
    }

    fn prepaint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, bounds: Bounds<Pixels>, child: &mut Self::RequestLayoutState, window: &mut Window, cx: &mut App) {
        // `bounds` is where the library put the menu, over its chip and kept inside the window.
        let menu = (f32::from(bounds.origin.x), f32::from(bounds.origin.x + bounds.size.width));
        let moved = self.pane.map_or(0.0, |pane| match &self.kept {
            Some(kept) => {
                let (moved, stood) = keep(menu, pane, self.edge, kept.get());
                kept.set(Some(stood));
                moved
            }
            None => shift(menu, pane, self.edge),
        });
        window.with_element_offset(gpui_kit::point(gpui_kit::px(moved), gpui_kit::px(0.0)), |window| {
            child.prepaint(window, cx);
        });
    }

    fn paint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, _bounds: Bounds<Pixels>, child: &mut Self::RequestLayoutState, _prepaint: &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f32 = 296.0;

    fn inside(menu_left: f32, pane: (f32, f32), edge: f32) -> (f32, f32) {
        let moved = shift((menu_left, menu_left + WIDTH), pane, edge);
        (menu_left + moved, menu_left + moved + WIDTH)
    }

    #[test]
    fn a_menu_that_is_inside_the_pane_with_its_edge_is_not_moved() {
        assert_eq!(shift((60.0, 60.0 + WIDTH), (0.0, 860.0), 4.0), 0.0);
        assert_eq!(shift((4.0, 4.0 + WIDTH), (0.0, 300.0 + 100.0), 4.0), 0.0, "at the edge's own distance");
        assert_eq!(shift((560.0, 560.0 + WIDTH), (240.0, 1100.0), 4.0), 0.0, "a pane that begins far from the window's edge");
    }

    #[test]
    fn a_menu_that_runs_over_the_right_edge_is_moved_back_by_what_runs_over_and_the_edge() {
        // The chip at 52 in a pane of 300: the menu would end at 348.
        let (left, right) = inside(52.0, (0.0, 300.0), 4.0);
        assert!(left >= 0.0 && right <= 300.0, "inside: {left} {right}");
        // In a pane of 410 it ends at 406: four points from the edge, where it is kept.
        assert_eq!(inside(130.0, (0.0, 410.0), 4.0), (110.0, 406.0));
        // A pane that is 25 from the window's left: the same, in the window's own numbers.
        assert_eq!(inside(155.0, (25.0, 435.0), 4.0), (135.0, 431.0));
    }

    #[test]
    fn a_menu_that_is_left_of_the_pane_is_moved_in_to_its_edge() {
        assert_eq!(inside(-30.0, (0.0, 860.0), 4.0), (4.0, 4.0 + WIDTH));
        assert_eq!(inside(100.0, (240.0, 1100.0), 4.0), (244.0, 244.0 + WIDTH));
    }

    #[test]
    fn a_pane_a_little_wider_than_the_menu_has_it_in_the_middle_and_a_narrower_one_has_its_left_edge() {
        assert_eq!(inside(52.0, (0.0, 300.0), 4.0), (2.0, 298.0), "four points of room are two on each side");
        assert_eq!(inside(52.0, (0.0, WIDTH), 4.0), (0.0, WIDTH), "a pane of the menu's own width");
        let (left, _) = inside(52.0, (25.0, 25.0 + 240.0), 4.0);
        assert_eq!(left, 25.0, "a pane narrower than the menu: the left edge, where the words are");
    }

    #[test]
    fn at_every_width_and_every_place_the_menu_ends_inside_the_pane_and_a_second_look_moves_it_no_more() {
        for left_of_pane in [0.0, 25.0, 240.0] {
            for width in (300..=1440).step_by(7) {
                let pane = (left_of_pane, left_of_pane + width as f32);
                for chip in (-40..=1500).step_by(13) {
                    let (left, right) = inside(chip as f32, pane, 4.0);
                    assert!(left >= pane.0 - 0.5 && right <= pane.1 + 0.5, "pane {pane:?}, menu from {chip}: ends at {left} {right}");
                    assert_eq!(shift((left, right), pane, 4.0), 0.0, "pane {pane:?}, menu from {chip}: where it was put it stays");
                }
            }
        }
    }

    #[test]
    fn a_menu_stays_where_it_first_stood_when_its_chip_moves_and_is_looked_at_anew_when_the_pane_or_its_width_changes() {
        let pane = (0.0, 860.0);
        let (moved, stood) = keep((300.0, 300.0 + WIDTH), pane, 4.0, None);
        assert_eq!(moved, 0.0, "inside the pane it stands where the library put it");
        // The chip is wider by 26 points: the library puts the menu 26 to the left, and it is moved back to where it stood; narrower by 40, the same.
        let (moved, again) = keep((274.0, 274.0 + WIDTH), pane, 4.0, Some(stood));
        assert_eq!((274.0 + moved, again), (300.0, stood));
        assert_eq!(340.0 + keep((340.0, 340.0 + WIDTH), pane, 4.0, Some(stood)).0, 300.0);
        // Another pane, or a menu of another width, is a new look: it stands where `shift` puts it.
        let (moved, new) = keep((274.0, 274.0 + WIDTH), (0.0, 700.0), 4.0, Some(stood));
        assert_eq!(moved, 0.0);
        assert_ne!(new, stood);
        assert_eq!(keep((274.0, 274.0 + 200.0), pane, 4.0, Some(stood)).0, 0.0);
        // A menu that was moved in from the pane's edge stays at that edge while its chip goes on moving.
        let (moved, stood) = keep((700.0, 700.0 + WIDTH), pane, 4.0, None);
        assert_eq!(700.0 + moved, 860.0 - 4.0 - WIDTH);
        assert_eq!(650.0 + keep((650.0, 650.0 + WIDTH), pane, 4.0, Some(stood)).0, 860.0 - 4.0 - WIDTH);
    }
}
