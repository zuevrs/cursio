//! Where the list of a row stands when the window has no room for it beside the first menu (`fix84_menu_narrow`, the backlog's `b49` and `b40`).
//!
//! The list of a row opens beside the menu: at its right, and at its left where only there is room. A pane under some 540 points (700 for the list of the models
//! with its field, which is 340 wide) has room at neither, and the library's rule (`anchored` with a margin, which pushes a box back in only when it runs over the
//! window's edge) left the list at the right and moved it back over the menu: over the very row that had opened it, so that a person could not see which row he
//! had pressed. ONE rule is made for it here, the same for every list (the models, the levels, the size of the window, the mode, the lists of the rows below
//! the second hairline): the list opens BELOW the lit row, over the rows under it, its top at the row's bottom edge, so that the row and the rows above it stay
//! seen; where the pane has no room below it opens ABOVE the row, its bottom at the row's top edge; and where it has room at neither it is still put under the
//! row (never over it) and the foot of the list is cut off by the pane. Sideways it begins at the menu's left edge, which is where a pointer that leaves the row
//! is, and is pushed in from the pane's edges; a list that is wider than the pane's room (the models' with their field in a pane of 300) is pushed in from the
//! window's edges instead, so that no part of it is cut off by the window (`room`, a mend of the round r98 after `chat_options_gui.sh` found it).
//!
//! The list is measured and put in place in the frame that draws it, as `inside` does the menu: its height is known only after its layout, and the measure of the
//! last frame would show it where it was for one frame.

use gpui_kit::{AnyElement, App, Bounds, Display, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Position, Style, Window, point, px};

/// At which flank of the menu a list has room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flank {
    Right,
    Left,
}

/// Where a list `list` points wide (with what stands between it and the menu) has room beside the menu, which stands from `menu.0` to `menu.1`, in a window
/// `window` points wide that a list is kept `edge` points from: at the right where it fits there, else at the left where it fits there, else nowhere.
pub fn beside(menu: (f32, f32), list: f32, window: f32, edge: f32) -> Option<Flank> {
    if menu.1 + list + edge <= window {
        Some(Flank::Right)
    } else if menu.0 - list >= edge {
        Some(Flank::Left)
    } else {
        None
    }
}

/// The top of a list `height` tall that has no room beside the menu, for the lit row `row` (its top and its bottom edge) and the `room` it may stand in (the
/// least top and the most bottom, the pane's margin taken off): the row's bottom edge where the list fits under it, else the list's bottom at the row's top edge
/// where it fits over it, else the row's bottom edge all the same: a pane so short that the list fits at neither side of the row shows the most of it that the
/// row lets be shown (the list is as near to the foot as it can be without being over the row) and the foot of the list is cut off by the pane.
pub fn top(row: (f32, f32), height: f32, room: (f32, f32)) -> f32 {
    let fits_under = row.1 + height <= room.1;
    let fits_over = row.0 - height >= room.0;
    if !fits_under && fits_over { row.0 - height } else { row.1 }
}

/// The left edge of a list `width` wide for a menu that begins at `menu`: the menu's, pushed in from the right edge of the `room` (the least left edge and the
/// most right edge, the pane's margin taken off) where it runs over it, and at the room's left edge where the list is wider than the room.
pub fn left(menu: f32, width: f32, room: (f32, f32)) -> f32 {
    menu.min(room.1 - width).max(room.0)
}

/// The room sideways for a list `width` points wide: the pane's (its two edges, the list kept `edge` points from each), and the WINDOW's where the pane has not the
/// room for it. A list as wide as the models' with their field (340) or the notes of a mode is wider than a pane of 300: kept at the pane's left edge it ran 7 to 19
/// points past the window's right edge (`chat_options_gui.sh` says so at 300 in three places), where the rule of the library that stood before this one kept every
/// list inside the window. The window is the room of last resort, so a list that fits in no pane is seen whole and not cut off at the window's edge.
pub fn room(pane: (f32, f32), width: f32, window: f32, edge: f32) -> (f32, f32) {
    let in_pane = (pane.0 + edge, pane.1 - edge);
    if width <= in_pane.1 - in_pane.0 { in_pane } else { (edge, window - edge) }
}

/// The list, put where `top` and `left` say. It stands in a box that has no size, at the menu's left edge and `reach` over the top of the lit row (the way the
/// library's `anchored` is held), and is `row` points tall at its row.
pub struct Stands {
    reach: f32,
    row: f32,
    /// The pane's edges sideways where a frame has drawn it (the window's where none has), and how far a list is kept from every edge.
    pane: Option<(f32, f32)>,
    edge: f32,
    child: Option<AnyElement>,
}

impl Stands {
    pub fn new(reach: f32, row: f32, pane: Option<(f32, f32)>, edge: f32, child: impl IntoElement) -> Self {
        Stands { reach, row, pane, edge, child: Some(child.into_any_element()) }
    }
}

impl IntoElement for Stands {
    type Element = Stands;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Stands {
    type RequestLayoutState = (AnyElement, LayoutId);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("the list is laid out once in a frame");
        let list = child.request_layout(window, cx);
        // Out of the flow of its parent, which is a box of no size, and as big as the list: as the library's `anchored` is laid out.
        let style = Style { position: Position::Absolute, display: Display::Flex, ..Style::default() };
        (window.request_layout(style, [list], cx), (child, list))
    }

    fn prepaint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, bounds: Bounds<Pixels>, state: &mut Self::RequestLayoutState, window: &mut Window, cx: &mut App) {
        let (child, list) = state;
        // `bounds` is where the box stands: at the menu's left edge, `reach` over the lit row.
        let size = window.layout_bounds(*list).size;
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let viewport = window.viewport_size();
        let across = f32::from(viewport.width);
        let sideways = self.pane.unwrap_or((0.0, across));
        let x = left(f32::from(bounds.origin.x), width, room(sideways, width, across, self.edge));
        let row_top = f32::from(bounds.origin.y) + self.reach;
        let y = top((row_top, row_top + self.row), height, (self.edge, f32::from(viewport.height) - self.edge));
        let moved = point(px(x - f32::from(bounds.origin.x)).round(), px(y - f32::from(bounds.origin.y)).round());
        window.with_element_offset(moved, |window| child.prepaint(window, cx));
    }

    fn paint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, _bounds: Bounds<Pixels>, state: &mut Self::RequestLayoutState, _prepaint: &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        state.0.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pane the tests stand in: 760 points high, a list kept 4 from its edges.
    const ROOM: (f32, f32) = (4.0, 756.0);

    #[test]
    fn a_list_that_fits_under_the_lit_row_has_its_top_at_the_rows_bottom_edge() {
        assert_eq!(top((100.0, 132.0), 200.0, ROOM), 132.0);
        assert_eq!(top((100.0, 132.0), 360.0, ROOM), 132.0, "the tallest list a menu has");
        assert_eq!(top((396.0, 428.0), 328.0, ROOM), 428.0, "to the last point that fits: the list's bottom is the room's");
    }

    #[test]
    fn a_list_that_does_not_fit_under_the_row_but_fits_over_it_has_its_bottom_at_the_rows_top_edge() {
        assert_eq!(top((600.0, 632.0), 200.0, ROOM), 400.0);
        assert_eq!(top((365.0, 397.0), 360.0, ROOM), 5.0, "one point too low to fit under it");
        assert_eq!(top((364.0, 396.0), 360.0, (4.0, 720.0)), 4.0, "to the last point that fits: the list's top is the room's");
    }

    #[test]
    fn a_list_that_fits_at_neither_side_stands_under_the_row_and_is_cut_off_at_the_foot_and_never_over_the_row() {
        // 500 tall in a pane of 760: under a row at 300 it would end at 832, over it begin at -200.
        assert_eq!(top((300.0, 332.0), 500.0, ROOM), 332.0, "under the row, though it is cut off at the foot");
        // The foot of the room is higher than the row's bottom edge: the list is still not put over the row.
        assert_eq!(top((300.0, 332.0), 500.0, (4.0, 320.0)), 332.0);
    }

    #[test]
    fn at_every_row_height_and_room_a_list_is_at_one_side_of_its_row_and_inside_the_room_where_it_fits() {
        for height in (40..=360).step_by(20) {
            for foot in (300..=900).step_by(30) {
                let room = (4.0, foot as f32 - 4.0);
                for row_top in (4..foot - 36).step_by(11) {
                    let row = (row_top as f32, row_top as f32 + 32.0);
                    let y = top(row, height as f32, room);
                    let end = y + height as f32;
                    assert!(y >= row.1 || end <= row.0, "the list [{y}, {end}] is over the row {row:?} in {room:?}");
                    if end > room.1 + 0.001 || y < room.0 - 0.001 {
                        let fits_under = row.1 + height as f32 <= room.1;
                        let fits_over = row.0 - height as f32 >= room.0;
                        assert!(!fits_under && !fits_over, "the list [{y}, {end}] runs out of {room:?} where it would fit at one side of {row:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_list_begins_at_the_menus_left_edge_and_is_pushed_in_from_the_edges_of_the_pane() {
        let room = (4.0, 406.0);
        assert_eq!(left(30.0, 260.0, room), 30.0, "it fits where the menu begins");
        assert_eq!(left(34.0, 372.0, room), 34.0, "to the last point that fits: its right edge is the room's");
        assert_eq!(left(35.0, 372.0, room), 34.0, "one point more and it is pushed back by one");
        assert_eq!(left(200.0, 260.0, room), 146.0, "pushed in from the right");
        assert_eq!(left(-20.0, 260.0, room), 4.0, "and from the left");
        assert_eq!(left(30.0, 340.0, (4.0, 296.0)), 4.0, "a list wider than the room has the room's left edge, as the library's own rule leaves it");
    }

    #[test]
    fn a_list_that_fits_the_pane_keeps_the_panes_room_and_one_that_does_not_takes_the_windows() {
        // A pane of 300 at the right of a rail of 50, in a window of 350: the pane's room is 292 wide, kept 4 from each edge.
        let pane = (50.0, 350.0);
        assert_eq!(room(pane, 260.0, 350.0, 4.0), (54.0, 346.0), "a list that fits has the pane's room");
        assert_eq!(room(pane, 292.0, 350.0, 4.0), (54.0, 346.0), "to the last point that fits");
        assert_eq!(room(pane, 293.0, 350.0, 4.0), (4.0, 346.0), "one point more and it is the window's");
        // The models' list with its field (340), the levels' (340) and the notes of the modes (about 300): none runs past the window's right edge.
        for width in [300.0_f32, 320.0, 340.0] {
            let room = room(pane, width, 350.0, 4.0);
            let x = left(57.0, width, room);
            assert!(x >= 4.0 && x + width <= 346.0, "a list {width} wide at {x} is not inside a window of 350 with a margin of 4");
        }
        // No pane drawn yet: the window is the pane, and the two rooms are the same.
        assert_eq!(room((0.0, 350.0), 340.0, 350.0, 4.0), (4.0, 346.0));
        // A window narrower than the list: it begins at the margin and the foot of its width is cut off, as before.
        assert_eq!(left(57.0, 340.0, room((0.0, 320.0), 340.0, 320.0, 4.0)), 4.0);
    }

    #[test]
    fn a_list_has_room_at_the_right_of_the_menu_first_then_at_its_left_and_else_nowhere() {
        // A menu of 296 from 30 to 326, a list of 262 with the 2 points before it, the window's margin of 4.
        assert_eq!(beside((30.0, 326.0), 262.0, 600.0, 4.0), Some(Flank::Right));
        assert_eq!(beside((30.0, 326.0), 262.0, 592.0, 4.0), Some(Flank::Right), "to the last point that fits");
        assert_eq!(beside((30.0, 326.0), 262.0, 591.0, 4.0), None, "one point short, and there is no room at the left of a menu that begins at 30");
        assert_eq!(beside((300.0, 596.0), 262.0, 600.0, 4.0), Some(Flank::Left), "a menu that stands at the right of the window has it at its left");
        assert_eq!(beside((266.0, 562.0), 262.0, 600.0, 4.0), Some(Flank::Left), "to the last point that fits at the left");
        assert_eq!(beside((265.0, 561.0), 262.0, 600.0, 4.0), None);
        assert_eq!(beside((2.0, 298.0), 182.0, 300.0, 4.0), None, "a pane of 300: no list has room beside a menu of 296");
    }
}
