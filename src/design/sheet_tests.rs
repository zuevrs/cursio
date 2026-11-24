//! The sheet as arithmetic (`sheet.rs`, b3440): that the panes of a tree on a sheet meet with no ground between them, that a pane is round at the corners that are the sheet's and
//! at none else, where a line lies and how far each of the two scopes takes it, that a hand takes hold of the line and never of what goes on past the sheet, and that the
//! tones of a line are told apart in every colour scheme. Rectangles and colours: no window, and no number of the look is pinned.

use super::continuous::Radii;
use super::sheet::{LINE, corners, cover, grip_rect, line_colour, line_rect, on, pane_gap, set_surface};
use crate::config::{PaneSurface, SheetLineTone, SheetLines};
use crate::layout::{Axis, Node, Rect};
use crate::theme::{Theme, luminance, schemes};

const RADIUS: f32 = 10.0;
/// How far over the panes beside a seam a hand may take hold of it, as the window asks for it (`Workspace::divider_reach`): any number does for the arithmetic.
const GRIP: f32 = 4.0;
const SHEET: Rect = Rect { x: 8.0, y: 8.0, w: 1000.0, h: 600.0 };

fn leaf(id: u32) -> Box<Node> {
    Box::new(Node::Leaf(id))
}

fn split(axis: Axis, ratio: f32, first: Box<Node>, second: Box<Node>) -> Box<Node> {
    Box::new(Node::Split { axis, ratio, placed: false, first, second })
}

/// The tree of two columns, the second split into two rows: three panes, one seam that runs the whole height and one that runs half the width.
fn l_shaped() -> Node {
    *split(Axis::Columns, 0.5, leaf(1), split(Axis::Rows, 0.5, leaf(2), leaf(3)))
}

/// A tree laid out on the sheet as the window lays it out now.
fn laid(tree: &Node) -> crate::layout::Layout {
    tree.layout(SHEET, pane_gap(8.0))
}

fn corners_of(layout: &crate::layout::Layout, id: u32) -> Radii {
    corners(layout.rect_of(id).expect("the pane is laid out"), SHEET, RADIUS)
}

fn round(top_left: bool, top_right: bool, bottom_right: bool, bottom_left: bool) -> Radii {
    let at = |own: bool| if own { RADIUS } else { 0.0 };
    Radii { top_left: at(top_left), top_right: at(top_right), bottom_right: at(bottom_right), bottom_left: at(bottom_left) }
}

fn themes() -> Vec<(&'static str, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name, Theme::from_scheme(scheme))).collect()
}

#[test]
fn cards_keep_the_gap_between_panes_and_a_sheet_has_none() {
    set_surface(PaneSurface::Cards);
    assert!(!on());
    assert_eq!(pane_gap(8.0), 8.0, "cards: the ground between two panes is what it always was");
    set_surface(PaneSurface::Sheet);
    assert!(on());
    assert_eq!(pane_gap(8.0), 0.0, "a sheet: what parts two panes takes no room");
    set_surface(PaneSurface::Cards);
    assert_eq!(pane_gap(8.0), 8.0, "and the look goes back when the choice does");
}

#[test]
fn the_panes_of_a_tree_on_a_sheet_meet_and_fill_the_room_with_nothing_between_them() {
    set_surface(PaneSurface::Sheet);
    let layout = laid(&l_shaped());
    let (one, two, three) = (layout.rect_of(1).unwrap(), layout.rect_of(2).unwrap(), layout.rect_of(3).unwrap());
    assert_eq!(one.right(), two.x, "the first pane's edge is the second's");
    assert_eq!(two.bottom(), three.y, "and the one above is the one below's");
    assert_eq!(one.w + two.w, SHEET.w, "the columns are the whole width");
    assert_eq!(two.h + three.h, SHEET.h, "and the rows the whole height");
    assert_eq!(cover(layout.panes.iter().map(|(_, rect)| *rect)), Some(SHEET), "what the panes cover together is the room the tree was laid out in");
    for divider in &layout.dividers {
        assert!(divider.rect.w == 0.0 || divider.rect.h == 0.0, "a divider has no room of its own on a sheet: {:?}", divider.rect);
    }
    set_surface(PaneSurface::Cards);
}

#[test]
fn cards_leave_the_ground_between_panes_that_they_always_did() {
    set_surface(PaneSurface::Cards);
    let layout = laid(&l_shaped());
    let (one, two) = (layout.rect_of(1).unwrap(), layout.rect_of(2).unwrap());
    assert_eq!(two.x - one.right(), 8.0);
}

#[test]
fn a_pane_is_round_only_at_the_corners_that_are_the_sheets_own() {
    set_surface(PaneSurface::Sheet);
    let layout = laid(&l_shaped());
    assert_eq!(corners_of(&layout, 1), round(true, false, false, true), "the pane at the left edge: both its left corners");
    assert_eq!(corners_of(&layout, 2), round(false, true, false, false), "the one at the top right: that corner only");
    assert_eq!(corners_of(&layout, 3), round(false, false, true, false), "and the one at the foot: that one only");
    set_surface(PaneSurface::Cards);
}

#[test]
fn a_pane_in_the_middle_is_square_and_a_pane_that_is_all_of_the_sheet_is_round_all_round() {
    set_surface(PaneSurface::Sheet);
    let rows = *split(Axis::Rows, 0.34, leaf(1), split(Axis::Rows, 0.5, leaf(2), leaf(3)));
    let layout = laid(&rows);
    assert_eq!(corners_of(&layout, 1), round(true, true, false, false));
    assert_eq!(corners_of(&layout, 2), round(false, false, false, false), "the middle of three rows has no corner of the sheet");
    assert_eq!(corners_of(&layout, 3), round(false, false, true, true));
    let alone = laid(&Node::Leaf(7));
    assert_eq!(corners_of(&alone, 7), round(true, true, true, true), "one pane is the sheet and has all four");
    set_surface(PaneSurface::Cards);
}

#[test]
fn a_grid_of_four_has_one_corner_of_the_sheet_in_each_pane() {
    set_surface(PaneSurface::Sheet);
    let grid = *split(Axis::Columns, 0.5, split(Axis::Rows, 0.5, leaf(1), leaf(2)), split(Axis::Rows, 0.5, leaf(3), leaf(4)));
    let layout = laid(&grid);
    assert_eq!(corners_of(&layout, 1), round(true, false, false, false));
    assert_eq!(corners_of(&layout, 2), round(false, false, false, true));
    assert_eq!(corners_of(&layout, 3), round(false, true, false, false));
    assert_eq!(corners_of(&layout, 4), round(false, false, true, false));
    set_surface(PaneSurface::Cards);
}

#[test]
fn a_corner_is_the_sheets_when_the_edges_are_within_the_arithmetic_of_the_layouts_floats() {
    let pane = Rect::new(SHEET.x + 0.3, SHEET.y - 0.4, 400.0, SHEET.h);
    assert_eq!(corners(pane, SHEET, RADIUS).top_left, RADIUS, "a third of a point off is the same edge");
    let apart = Rect::new(SHEET.x + 3.0, SHEET.y, 400.0, SHEET.h);
    assert_eq!(corners(apart, SHEET, RADIUS).top_left, 0.0, "three points off is not");
}

#[test]
fn a_line_lies_on_the_seam_and_is_as_long_as_the_split_it_parts() {
    set_surface(PaneSurface::Sheet);
    let layout = laid(&l_shaped());
    let (vertical, horizontal) = (&layout.dividers[0], &layout.dividers[1]);
    let seam = layout.rect_of(2).unwrap();
    let down = line_rect(vertical, SHEET, SheetLines::BetweenPanes, 8.0);
    assert!((down.x + LINE / 2.0 - seam.x).abs() <= LINE, "the line is on the seam of the columns: {down:?} and {seam:?}");
    assert_eq!((down.y, down.h, down.w), (SHEET.y, SHEET.h, LINE), "the line of the columns runs the whole height");
    let across = line_rect(horizontal, SHEET, SheetLines::BetweenPanes, 8.0);
    assert!((across.y + LINE / 2.0 - seam.bottom()).abs() <= LINE, "the line of the rows is on their seam");
    assert_eq!((across.x, across.right(), across.h), (seam.x, SHEET.right(), LINE), "and runs the width of the second column and no more");
    set_surface(PaneSurface::Cards);
}

#[test]
fn top_and_bottom_takes_a_line_that_reaches_the_edge_on_through_the_ground_and_a_line_that_stops_short_stops() {
    set_surface(PaneSurface::Sheet);
    let layout = laid(&l_shaped());
    let (vertical, horizontal) = (&layout.dividers[0], &layout.dividers[1]);
    let between = line_rect(vertical, SHEET, SheetLines::BetweenPanes, 8.0);
    let through = line_rect(vertical, SHEET, SheetLines::TopAndBottom, 8.0);
    assert_eq!((through.y, through.bottom()), (between.y - 8.0, between.bottom() + 8.0), "the line of the columns goes on past both ends of the sheet");
    assert_eq!((through.x, through.w), (between.x, between.w), "and stays where it was across");
    let between = line_rect(horizontal, SHEET, SheetLines::BetweenPanes, 8.0);
    let through = line_rect(horizontal, SHEET, SheetLines::TopAndBottom, 8.0);
    assert_eq!(through.x, between.x, "the line of the rows begins at the seam of the columns, which is not the edge of the sheet, and stops there");
    assert_eq!(through.right(), between.right() + 8.0, "and goes on past the edge that it does reach");
    set_surface(PaneSurface::Cards);
}

#[test]
fn a_line_inside_one_half_of_the_sheet_is_the_same_in_both_scopes() {
    set_surface(PaneSurface::Sheet);
    // Three columns, the middle one split in two rows: the line of the rows touches neither edge of the sheet.
    let tree = *split(Axis::Columns, 0.33, leaf(1), split(Axis::Columns, 0.5, split(Axis::Rows, 0.5, leaf(2), leaf(3)), leaf(4)));
    let layout = laid(&tree);
    let rows = layout.dividers.iter().find(|divider| divider.axis == Axis::Rows).expect("the middle column is split in rows");
    assert_eq!(line_rect(rows, SHEET, SheetLines::BetweenPanes, 8.0), line_rect(rows, SHEET, SheetLines::TopAndBottom, 8.0));
    set_surface(PaneSurface::Cards);
}

#[test]
fn the_strip_that_takes_hold_of_a_line_is_over_the_panes_beside_it_and_never_over_what_goes_on_past_the_sheet() {
    set_surface(PaneSurface::Sheet);
    let layout = laid(&l_shaped());
    let vertical = &layout.dividers[0];
    let line = line_rect(vertical, SHEET, SheetLines::BetweenPanes, 8.0);
    let grip = grip_rect(vertical, SHEET, GRIP);
    assert_eq!((grip.x, grip.right()), (line.x - GRIP, line.right() + GRIP), "a hand is taken in on each side of the line, over the two panes");
    assert_eq!((grip.y, grip.h), (line.y, line.h), "and it is as long as the split, not longer where the line goes on through the ground");
    let horizontal = &layout.dividers[1];
    let across = grip_rect(horizontal, SHEET, GRIP);
    assert_eq!(grip_rect(horizontal, SHEET, 0.0), line_rect(horizontal, SHEET, SheetLines::BetweenPanes, 8.0), "a pane that keeps no room round its content gives no reach");
    let line = line_rect(horizontal, SHEET, SheetLines::BetweenPanes, 8.0);
    assert_eq!((across.y, across.bottom(), across.x, across.w), (line.y - GRIP, line.bottom() + GRIP, line.x, line.w));
    set_surface(PaneSurface::Cards);
}

#[test]
fn the_line_of_a_sheet_is_the_line_of_a_card_and_darker_and_lighter_go_the_other_ways_in_every_scheme() {
    for (name, theme) in themes() {
        // Mended to the new fact (his A1085g, rule 8): the card's line is `design::card_line` and no longer the theme's `card_border`, which the rails and the blocks of a Thread keep.
        assert_eq!(line_colour(&theme, SheetLineTone::Automatic), super::card_line(&theme), "{name}: a sheet and a card have one line");
        let (darker, lighter) = (line_colour(&theme, SheetLineTone::Darker), line_colour(&theme, SheetLineTone::Lighter));
        assert!(luminance(darker) < luminance(lighter), "{name}: darker is darker than lighter");
        for (tone, colour) in [("darker", darker), ("lighter", lighter)] {
            assert!(colour.a > 0.0 && colour.a <= 1.0, "{name}: {tone} is a line that is seen and is not a solid wall");
        }
        assert!(darker.a >= theme.card_border.a && lighter.a >= theme.card_border.a, "{name}: a pushed line is no fainter than the card's own");
    }
}

/// The keys that go to the next pane and the ones that move a divider read the layout as it stands, so they must find their way where the panes touch and a divider is a line of no width,
/// and a pointer at a place along a split must come to the ratio that puts the seam there.
#[test]
fn the_next_pane_and_the_divider_of_a_key_are_found_where_the_panes_touch() {
    use crate::layout::{Direction, divider_beside, neighbour, ratio_for, resize_divider};
    set_surface(PaneSurface::Sheet);
    let layout = laid(&l_shaped());
    assert_eq!(neighbour(&layout, 2, Direction::Down), Some(3));
    assert_eq!(neighbour(&layout, 3, Direction::Up), Some(2));
    assert_eq!(neighbour(&layout, 2, Direction::Left), Some(1));
    assert_eq!(neighbour(&layout, 3, Direction::Left), Some(1));
    assert!(matches!(neighbour(&layout, 1, Direction::Right), Some(2 | 3)), "the first pane has a pane to its right");
    assert_eq!(neighbour(&layout, 1, Direction::Left), None, "and none past the sheet's edge");
    assert_eq!(neighbour(&layout, 2, Direction::Right), None);
    assert_eq!(divider_beside(&layout, 1, Direction::Right).map(|divider| divider.axis), Some(Axis::Columns));
    assert_eq!(divider_beside(&layout, 2, Direction::Down).map(|divider| divider.axis), Some(Axis::Rows));
    assert_eq!(divider_beside(&layout, 3, Direction::Up).map(|divider| divider.axis), Some(Axis::Rows));
    assert!(divider_beside(&layout, 1, Direction::Left).is_none(), "no divider at the sheet's edge");
    let (divider, toward_second) = resize_divider(&layout, 1, Direction::Right).expect("the arrow moves the seam beside the pane");
    assert_eq!((divider.axis, toward_second), (Axis::Columns, true));
    assert_eq!(ratio_for(SHEET, Axis::Columns, pane_gap(8.0), SHEET.x + 250.0), 0.25, "a pointer a quarter of the way along puts the seam there, with no gap to take off");
    set_surface(PaneSurface::Cards);
}
