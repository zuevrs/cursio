//! A float as plain arithmetic: where it sits in a tab, how big it is, which way it goes back into the split, and what it covers. The window's
//! drawing (`frame.rs`) and its hands (`mod.rs`, `drag.rs`) only read these, so that `float_tests.rs` can pin each number against Tern 0.9.5's
//! picture in picture (the evidence of the study `research18_tern_tabs_panes`: `css_pip.txt`, `css_drag_drop.txt`): an inset of 12 points from the tab's
//! edges, about 38 per cent of its width and 34 per cent of its height when it was never sized, never under 240 by 150 nor over 55 per cent of the tab's
//! width or 60 of its height, a slim head of 26. A float that comes out of a tile is the size of that tile within those bounds (`size_of_tile`).

use crate::layout::{Axis, Direction, Node, PaneId, Place, Rect, Side};

/// How many floats a tab keeps.
pub(in crate::workspace) const MAX_FLOATS: usize = 3;
/// How far a float stands from the edges of the tab (Tern's `--pip-inset`).
pub(in crate::workspace) const INSET: f32 = 12.0;
/// The slim head of a float: its picture and name, and Return and Close at its end.
pub(in crate::workspace) const HEAD: f32 = 26.0;
/// How much of the tab's room a float takes when it was never resized: 38 per cent of the width and 34 of the height.
pub(in crate::workspace) const WIDTH_SHARE: f32 = 0.38;
pub(in crate::workspace) const HEIGHT_SHARE: f32 = 0.34;
/// The least a float is, in points, and the most it takes of the tab. 240 across is the smallest that a floating window of Rex Beta may be (it was 260, Tern's); the
/// 150 down is the same in both. The most is 55 per cent of the tab's width and 60 of its height, the two bounds that Rex Beta holds the frame of a window that comes out
/// of its tile to (it was half of each way, which made a tall pane's float shorter than its tile needed and a wide one narrower).
pub(in crate::workspace) const MIN_W: f32 = 240.0;
pub(in crate::workspace) const MIN_H: f32 = 150.0;
pub(in crate::workspace) const MAX_W_SHARE: f32 = 0.55;
pub(in crate::workspace) const MAX_H_SHARE: f32 = 0.60;
/// A tab with less room than this across draws no floats: they are docked beside their panes while it is narrow, and come back to their
/// corners when it grows (the floats stay in the state either way).
pub(in crate::workspace) const NARROW: f32 = 520.0;
/// How much of a pane's width and height a corner zone takes while a pane is carried (and the least it is, in points).
pub(in crate::workspace) const CORNER_ZONE: f32 = 0.2;
pub(in crate::workspace) const CORNER_LEAST: f32 = 48.0;
/// How long a float glides to the corner it was let go near (Tern's drop box takes .14 s, a float .18 s).
pub(in crate::workspace) const SNAP_MS: u64 = 180;
/// How long a float stays see-through after the last key that was typed under it, and how clear it is then.
pub(in crate::workspace) const SEE_THROUGH_MS: u64 = 1500;
pub(in crate::workspace) const SEE_THROUGH: f32 = 0.22;

/// The four corners of a tab that a float stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::workspace) enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    /// The order in which a float that pops out takes a corner: the one Tern's picture has first, then the others.
    pub(in crate::workspace) const ALL: [Corner; 4] = [Corner::BottomRight, Corner::BottomLeft, Corner::TopRight, Corner::TopLeft];

    pub(in crate::workspace) fn at_left(self) -> bool {
        matches!(self, Corner::TopLeft | Corner::BottomLeft)
    }

    pub(in crate::workspace) fn at_top(self) -> bool {
        matches!(self, Corner::TopLeft | Corner::TopRight)
    }

    /// The word a script and the saved layout know it by.
    pub(in crate::workspace) fn word(self) -> &'static str {
        match self {
            Corner::TopLeft => "top-left",
            Corner::TopRight => "top-right",
            Corner::BottomLeft => "bottom-left",
            Corner::BottomRight => "bottom-right",
        }
    }

    /// A word that is none of the four reads as the corner Tern's picture has.
    pub(in crate::workspace) fn from_word(word: &str) -> Corner {
        Corner::ALL.into_iter().find(|corner| corner.word() == word).unwrap_or(Corner::BottomRight)
    }

    /// The corner at the left or right, top or bottom.
    pub(in crate::workspace) fn of(left: bool, top: bool) -> Corner {
        match (left, top) {
            (true, true) => Corner::TopLeft,
            (false, true) => Corner::TopRight,
            (true, false) => Corner::BottomLeft,
            (false, false) => Corner::BottomRight,
        }
    }

    /// The corner after this one, clockwise: top left, top right, bottom right, bottom left, and round again. `Move floating pane to the next corner` steps by it, so that four
    /// presses visit every corner and end where they began.
    pub(in crate::workspace) fn next_clockwise(self) -> Corner {
        match self {
            Corner::TopLeft => Corner::TopRight,
            Corner::TopRight => Corner::BottomRight,
            Corner::BottomRight => Corner::BottomLeft,
            Corner::BottomLeft => Corner::TopLeft,
        }
    }
}

/// How much of the tab's room a float takes, as shares of its width and height (what was chosen by resizing it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) struct Size {
    pub w: f32,
    pub h: f32,
}

impl Size {
    pub(in crate::workspace) const DEFAULT: Size = Size { w: WIDTH_SHARE, h: HEIGHT_SHARE };
}

/// Where a float stood before it popped out: the pane it was beside, which side of it, and the corner it was given. It goes back there only
/// while it still sits in that corner (Tern 0.9.4: "it now goes back into the split it left only while it still sits where it popped out").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Home {
    pub beside: PaneId,
    pub side: Side,
    pub corner: Corner,
}

/// One float of a tab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) struct Float {
    pub pane: PaneId,
    pub corner: Corner,
    /// None until it was resized: the default size.
    pub size: Option<Size>,
    /// The pane it floats over, which wears the ring while the float has the keyboard and which gives the tab its name. It is only a hint:
    /// `Floats::owner_of` takes the first tiled pane when this one is gone.
    pub owner: PaneId,
    pub home: Option<Home>,
    /// Put away (`Minimize floating pane`): the pane keeps running and stays one of the tab's panes, in `Floats` with its corner and size, and is
    /// not drawn: a chip in the strip along the foot of the tab stands for it until a press brings it back to the box it had.
    pub minimized: bool,
}

/// The size of a float in points in a tab with `area`: the share asked for, never under 240 by 150 nor over 55 per cent of the width or 60 of the
/// height (a tab too small for the least gives the most: it is not made bigger than the tab allows).
pub(in crate::workspace) fn size_in(area: Rect, size: Option<Size>) -> (f32, f32) {
    let size = size.unwrap_or(Size::DEFAULT);
    let fit = |share: f32, whole: f32, least: f32, most: f32| (share * whole).max(least).min(whole * most);
    (fit(size.w, area.w, MIN_W, MAX_W_SHARE), fit(size.h, area.h, MIN_H, MAX_H_SHARE))
}

/// The size a float has when it comes out of `tile`, a tile of a tab with `area`: the tile's own, held between the least and the most a float is (the frame of a window of
/// Rex Beta that is lifted out of its tile is made so), said as shares of the tab like every size that a float keeps. A tall pane gives a tall float and a wide one a wide float,
/// where every float used to be the same 38 by 34 per cent whatever it came from. The shares are held to the most after they are divided, so that a size read back from them
/// is never a hair over what a saved one may be (`state::from_state`).
pub(in crate::workspace) fn size_of_tile(area: Rect, tile: Rect) -> Size {
    let (w, h) = size_in(area, Some(Size { w: tile.w / area.w.max(1.0), h: tile.h / area.h.max(1.0) }));
    Size { w: (w / area.w.max(1.0)).clamp(0.05, MAX_W_SHARE), h: (h / area.h.max(1.0)).clamp(0.05, MAX_H_SHARE) }
}

/// The box of a float in `corner` of a tab with `area`, an inset from its edges.
pub(in crate::workspace) fn float_rect(area: Rect, corner: Corner, size: Option<Size>) -> Rect {
    let (w, h) = size_in(area, size);
    let x = if corner.at_left() { area.x + INSET } else { area.right() - INSET - w };
    let y = if corner.at_top() { area.y + INSET } else { area.bottom() - INSET - h };
    Rect::new(x, y, w, h)
}

/// The box of a float in the miniature of its tab (the card a tab shows when it is pointed at): the same corner and
/// the same shares of the picture's room as in the tab, with the inset taken in the same proportion (12 points in a tab 1000 wide). The
/// least size of the live float does not apply: a picture is a third of a tab.
pub(in crate::workspace) fn miniature(picture: Rect, corner: Corner, size: Option<Size>) -> Rect {
    let size = size.unwrap_or(Size::DEFAULT);
    let (w, h) = (picture.w * size.w.min(MAX_W_SHARE), picture.h * size.h.min(MAX_H_SHARE));
    let inset = (picture.w * INSET / 1000.0).clamp(1.5, INSET);
    let x = if corner.at_left() { picture.x + inset } else { picture.right() - inset - w };
    let y = if corner.at_top() { picture.y + inset } else { picture.bottom() - inset - h };
    Rect::new(x, y, w, h)
}

/// The corner of a tab that the point `x`, `y` is nearest to: the quarter of the tab it is in.
pub(in crate::workspace) fn corner_at(area: Rect, x: f32, y: f32) -> Corner {
    let (cx, cy) = area.center();
    Corner::of(x < cx, y < cy)
}

/// The corner a float takes when it pops out: the first of `Corner::ALL` that no other float of the tab has, or the first when all four are
/// taken (a tab keeps three, so one is always free).
pub(in crate::workspace) fn free_corner(taken: &[Corner]) -> Corner {
    Corner::ALL.into_iter().find(|corner| !taken.contains(corner)).unwrap_or(Corner::BottomRight)
}

/// How big a corner zone is in a pane of `width` by `height`.
pub(in crate::workspace) fn corner_zone_size(width: f32, height: f32) -> (f32, f32) {
    let fit = |whole: f32| (whole * CORNER_ZONE).max(CORNER_LEAST).min(whole * 0.3);
    (fit(width), fit(height))
}

/// The four corner zones of a pane of `width` by `height`, in the pane's own coordinates. They lie over the bands that the edges have
/// (`layout::edge_zones`) and take the drop first.
pub(in crate::workspace) fn corner_zones(width: f32, height: f32) -> [(Corner, Rect); 4] {
    let (across, down) = corner_zone_size(width, height);
    [
        (Corner::TopLeft, Rect::new(0.0, 0.0, across, down)),
        (Corner::TopRight, Rect::new(width - across, 0.0, across, down)),
        (Corner::BottomLeft, Rect::new(0.0, height - down, across, down)),
        (Corner::BottomRight, Rect::new(width - across, height - down, across, down)),
    ]
}

/// The corner of the TAB that a drop on `corner` of the pane `pane` means: the float stands in a corner of the tab, so it is the one nearest to
/// that corner of that pane.
pub(in crate::workspace) fn tab_corner_for(area: Rect, pane: Rect, corner: Corner) -> Corner {
    let x = if corner.at_left() { pane.x } else { pane.right() };
    let y = if corner.at_top() { pane.y } else { pane.bottom() };
    corner_at(area, x, y)
}

/// The pane under a float: the one whose box holds the float's middle, else the one it overlaps most, else none.
pub(in crate::workspace) fn pane_under(panes: &[(PaneId, Rect)], float: Rect) -> Option<PaneId> {
    let (cx, cy) = float.center();
    if let Some((id, _)) = panes.iter().find(|(_, rect)| cx >= rect.x && cx <= rect.right() && cy >= rect.y && cy <= rect.bottom()) {
        return Some(*id);
    }
    let overlap = |rect: &Rect| {
        let across = (float.right().min(rect.right()) - float.x.max(rect.x)).max(0.0);
        let down = (float.bottom().min(rect.bottom()) - float.y.max(rect.y)).max(0.0);
        across * down
    };
    panes
        .iter()
        .map(|(id, rect)| (*id, overlap(rect)))
        .filter(|(_, area)| *area > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Which side of the pane it floats over a float docks at: a pane that is wider than it is tall is split across (left or right, by the
/// side of the corner), a taller one down (top or bottom). A pane whose box is not known is split across.
pub(in crate::workspace) fn dock_side(corner: Corner, under: Option<Rect>) -> Side {
    let tall = under.is_some_and(|rect| rect.h > rect.w);
    match (tall, corner.at_left(), corner.at_top()) {
        (false, true, _) => Direction::Left,
        (false, false, _) => Direction::Right,
        (true, _, true) => Direction::Up,
        (true, _, false) => Direction::Down,
    }
}

/// Where a float goes when it is returned to the split (Tern's `Return to split`, ⌃⌘P): back where it left only while it still sits in the
/// corner it popped out to and the pane it stood beside is still tiled, else beside the pane under it on the side it sits. `tiled` are the
/// tiled panes of the tab and `under` the pane under the float, with its box when it is known (a tab that is not in front has no boxes).
/// None when the tab has no tiled pane.
pub(in crate::workspace) fn return_place(float: &Float, tiled: &[PaneId], under: Option<(PaneId, Option<Rect>)>) -> Option<Place> {
    if let Some(home) = float.home
        && home.corner == float.corner
        && tiled.contains(&home.beside)
    {
        return Some(Place::Beside(home.beside, home.side));
    }
    let (target, rect) = match under.filter(|(id, _)| tiled.contains(id)) {
        Some(under) => under,
        None => (*tiled.first()?, None),
    };
    Some(Place::Beside(target, dock_side(float.corner, rect)))
}

/// The leaf at the near end of a subtree, going down its first children (`first`) or its second ones.
fn leaf_at_end(node: &Node, first: bool) -> PaneId {
    match node {
        Node::Leaf(id) => *id,
        Node::Split { first: a, second: b, .. } => leaf_at_end(if first { a } else { b }, first),
    }
}

/// Where `id` stands in `root`: the pane it is beside and the side of that pane it is on, as the place it would be put back to.
/// The pane beside is the leaf of its sibling that touches it. None for a pane that is alone or not in the tree.
pub(in crate::workspace) fn home_of(root: &Node, id: PaneId) -> Option<(PaneId, Side)> {
    let Node::Split { axis, first, second, .. } = root else {
        return None;
    };
    let side = |before: bool| match (axis, before) {
        (Axis::Columns, true) => Direction::Left,
        (Axis::Columns, false) => Direction::Right,
        (Axis::Rows, true) => Direction::Up,
        (Axis::Rows, false) => Direction::Down,
    };
    match (&**first, &**second) {
        (Node::Leaf(leaf), sibling) if *leaf == id => Some((leaf_at_end(sibling, true), side(true))),
        (sibling, Node::Leaf(leaf)) if *leaf == id => Some((leaf_at_end(sibling, false), side(false))),
        _ => home_of(first, id).or_else(|| home_of(second, id)),
    }
}

/// Which part of a float a resize holds: its inner corner, or one of its inner edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Grip {
    Corner,
    Across,
    Down,
}

/// The size a float has after its `grip` was dragged by `dx`, `dy` points from where it was `before` (in points): the inner edges move, so a
/// float at the right grows to the left as the pointer goes left. Held to the least and the most, and said as shares of the tab.
pub(in crate::workspace) fn resized(area: Rect, corner: Corner, before: (f32, f32), grip: Grip, dx: f32, dy: f32) -> Size {
    let wider = if corner.at_left() { dx } else { -dx };
    let taller = if corner.at_top() { dy } else { -dy };
    let (mut w, mut h) = before;
    if grip != Grip::Down {
        w += wider;
    }
    if grip != Grip::Across {
        h += taller;
    }
    let share = |points: f32, whole: f32, least: f32, most: f32| (points.max(least).min(whole * most) / whole.max(1.0)).clamp(0.05, most);
    Size { w: share(w, area.w, MIN_W, MAX_W_SHARE), h: share(h, area.h, MIN_H, MAX_H_SHARE) }
}

/// Whether a float is drawn over the part of the pane under it where the person types: the pane's cursor line or the field of its Thread. A
/// float that covers it turns see-through while keys are typed there, and clear again when they stop.
pub(in crate::workspace) fn covers(float: Rect, typing: Rect) -> bool {
    float.x < typing.right() && float.right() > typing.x && float.y < typing.bottom() && float.bottom() > typing.y
}

/// How clear a float is `since_ms` after the last key typed in the pane under it, when it covers the typing line: see-through at once and
/// clear again after `SEE_THROUGH_MS`.
pub(in crate::workspace) fn clearness(covers_typing: bool, since_ms: Option<u64>) -> f32 {
    match since_ms {
        Some(ms) if covers_typing && ms < SEE_THROUGH_MS => SEE_THROUGH,
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rect {
        Rect::new(0.0, 40.0, 1000.0, 700.0)
    }

    #[test]
    fn a_float_that_was_never_resized_is_38_by_34_per_cent_with_an_inset_of_12_from_each_edge() {
        let at = |corner| float_rect(area(), corner, None);
        assert_eq!(at(Corner::BottomRight), Rect::new(1000.0 - 12.0 - 380.0, 40.0 + 700.0 - 12.0 - 238.0, 380.0, 238.0));
        assert_eq!(at(Corner::TopLeft), Rect::new(12.0, 52.0, 380.0, 238.0));
        assert_eq!(at(Corner::TopRight).x, 608.0);
        assert_eq!(at(Corner::BottomLeft).y, 490.0);
    }

    #[test]
    fn a_miniature_keeps_the_corner_the_shares_and_the_proportion_of_the_inset() {
        let picture = Rect::new(0.0, 0.0, 300.0, 187.0);
        let at = |corner, size| miniature(picture, corner, size);
        let made = at(Corner::BottomRight, None);
        assert!((made.w - 114.0).abs() < 0.01 && (made.h - 63.58).abs() < 0.01, "{made:?}: 38 by 34 per cent of the picture");
        assert!((picture.right() - made.right() - 3.6).abs() < 0.01 && (picture.bottom() - made.bottom() - 3.6).abs() < 0.01, "{made:?}: an inset of 12 in a thousand");
        let top_left = at(Corner::TopLeft, None);
        assert!((top_left.x - 3.6).abs() < 0.01 && (top_left.y - 3.6).abs() < 0.01, "{top_left:?}");
        // A float that was made bigger by hand is that share of the picture too, and never over the most that a float has. Mended to the new fact (rule 8, zone of the floats of
        // the Rex pass): the most is 55 per cent across and 60 down, no longer half each way; the line is said with the constants, so it pins the holding and not the numbers.
        assert_eq!(at(Corner::TopRight, Some(Size { w: 0.5, h: 0.5 })).w, 150.0);
        let most = at(Corner::TopRight, Some(Size { w: 0.9, h: 0.9 }));
        assert_eq!((most.w, most.h), (picture.w * MAX_W_SHARE, picture.h * MAX_H_SHARE), "the most a float has");
        // A tiny picture never has an inset of less than a point and a half, nor one of more than the live 12.
        assert_eq!(miniature(Rect::new(0.0, 0.0, 50.0, 30.0), Corner::TopLeft, None).x, 1.5);
        assert_eq!(miniature(Rect::new(0.0, 0.0, 4000.0, 2000.0), Corner::TopLeft, None).x, 12.0);
    }

    #[test]
    fn it_is_never_under_240_by_150_nor_over_55_per_cent_of_the_width_or_60_of_the_height() {
        // 38 per cent of 600 is 228: the least wins. 34 per cent of 400 is 136: the least wins.
        // Mended to the new fact (rule 8, zone S9 of the Rex pass): the least is 240 across, the smallest a floating window of Rex Beta may be (it was 260, Tern's).
        let small = Rect::new(0.0, 0.0, 600.0, 400.0);
        assert_eq!(size_in(small, None), (240.0, 150.0));
        // A share of 0.9 is held to the most: it was half the tab each way and is now 55 per cent across and 60 down (the line says it with the constants, a pin of the holding).
        assert_eq!(size_in(area(), Some(Size { w: 0.9, h: 0.9 })), (area().w * MAX_W_SHARE, area().h * MAX_H_SHARE));
        // A tab too small for the least gives the most of it: the float is never bigger than the tab allows.
        let tiny = Rect::new(0.0, 0.0, 400.0, 200.0);
        assert_eq!(size_in(tiny, None), (tiny.w * MAX_W_SHARE, tiny.h * MAX_H_SHARE));
    }

    #[test]
    fn a_point_is_nearest_the_corner_of_the_quarter_it_is_in() {
        assert_eq!(corner_at(area(), 10.0, 50.0), Corner::TopLeft);
        assert_eq!(corner_at(area(), 990.0, 50.0), Corner::TopRight);
        assert_eq!(corner_at(area(), 10.0, 700.0), Corner::BottomLeft);
        assert_eq!(corner_at(area(), 990.0, 700.0), Corner::BottomRight);
    }

    #[test]
    fn a_float_that_pops_out_takes_the_first_free_corner_in_the_order_of_the_picture() {
        assert_eq!(free_corner(&[]), Corner::BottomRight);
        assert_eq!(free_corner(&[Corner::BottomRight]), Corner::BottomLeft);
        assert_eq!(free_corner(&[Corner::BottomRight, Corner::BottomLeft]), Corner::TopRight);
        assert_eq!(free_corner(&[Corner::BottomRight, Corner::BottomLeft, Corner::TopRight]), Corner::TopLeft);
    }

    #[test]
    fn the_corners_have_words_and_an_unknown_word_is_the_corner_of_the_picture() {
        for corner in Corner::ALL {
            assert_eq!(Corner::from_word(corner.word()), corner);
        }
        assert_eq!(Corner::from_word("middle"), Corner::BottomRight);
        assert_eq!(Corner::of(true, true), Corner::TopLeft);
        assert_eq!(Corner::of(false, false), Corner::BottomRight);
    }

    #[test]
    fn the_four_corner_zones_lie_in_the_four_corners_of_a_pane_and_leave_its_middle_alone() {
        let zones = corner_zones(600.0, 400.0);
        assert_eq!(zones[0], (Corner::TopLeft, Rect::new(0.0, 0.0, 120.0, 80.0)));
        assert_eq!(zones[3], (Corner::BottomRight, Rect::new(480.0, 320.0, 120.0, 80.0)));
        for (_, zone) in zones {
            assert!(zone.w <= 600.0 * 0.3 && zone.h <= 400.0 * 0.3);
        }
        // A small pane still has a target of 48 points, but never more than 30 per cent of the pane.
        assert_eq!(corner_zone_size(140.0, 140.0), (42.0, 42.0));
        assert_eq!(corner_zone_size(300.0, 300.0), (60.0, 60.0));
        assert_eq!(corner_zone_size(200.0, 200.0), (48.0, 48.0));
    }

    #[test]
    fn a_drop_on_a_corner_of_a_pane_means_the_corner_of_the_tab_nearest_to_it() {
        let left_pane = Rect::new(0.0, 40.0, 300.0, 700.0);
        let right_pane = Rect::new(310.0, 40.0, 690.0, 700.0);
        assert_eq!(tab_corner_for(area(), left_pane, Corner::BottomLeft), Corner::BottomLeft);
        // The bottom right of the left pane is at 300, which is the left half of the tab.
        assert_eq!(tab_corner_for(area(), left_pane, Corner::BottomRight), Corner::BottomLeft);
        // The top left of the right pane is at 310, which is in the left half of a tab 1000 wide: the corner of the tab is the left one.
        assert_eq!(tab_corner_for(area(), right_pane, Corner::TopLeft), Corner::TopLeft);
        assert_eq!(tab_corner_for(area(), right_pane, Corner::TopRight), Corner::TopRight);
    }

    #[test]
    fn the_pane_under_a_float_holds_its_middle_else_is_the_one_it_overlaps_most() {
        let panes = [(1, Rect::new(0.0, 0.0, 500.0, 700.0)), (2, Rect::new(510.0, 0.0, 490.0, 700.0))];
        assert_eq!(pane_under(&panes, Rect::new(600.0, 400.0, 380.0, 238.0)), Some(2));
        // The middle is in the gap between the two: the one that it overlaps more wins.
        assert_eq!(pane_under(&panes, Rect::new(300.0, 100.0, 215.0, 100.0)), Some(1));
        assert_eq!(pane_under(&panes, Rect::new(2000.0, 0.0, 10.0, 10.0)), None);
        assert_eq!(pane_under(&[], Rect::new(0.0, 0.0, 10.0, 10.0)), None);
    }

    fn float_at(corner: Corner, home: Option<Home>) -> Float {
        Float { pane: 9, corner, size: None, owner: 1, home, minimized: false }
    }

    /// The table of Return to split (Tern 0.9.4's line): the float's corner, whether it popped out of there, the panes there are, and where it goes.
    #[test]
    fn return_to_split_goes_back_only_while_the_float_sits_where_it_popped_out_else_beside_the_pane_under_it() {
        let home = Home { beside: 2, side: Direction::Right, corner: Corner::BottomRight };
        let wide = Rect::new(0.0, 0.0, 600.0, 300.0);
        let tall = Rect::new(0.0, 0.0, 300.0, 600.0);
        // One row of the table: the float, the panes of the tab, the pane under the float (and the box it is in), and where the float goes.
        type Row = (Float, Vec<PaneId>, Option<(PaneId, Option<Rect>)>, Option<Place>);
        let cases: [Row; 10] = [
            // Still in the corner it popped to, and the pane it stood beside is still tiled: back where it was.
            (float_at(Corner::BottomRight, Some(home)), vec![1, 2], Some((1, Some(wide))), Some(Place::Beside(2, Direction::Right))),
            // Thrown to another corner: beside the pane under it, on the side it sits (a wide pane: left).
            (float_at(Corner::BottomLeft, Some(home)), vec![1, 2], Some((1, Some(wide))), Some(Place::Beside(1, Direction::Left))),
            (float_at(Corner::TopRight, Some(home)), vec![1, 2], Some((1, Some(wide))), Some(Place::Beside(1, Direction::Right))),
            // A tall pane under it: above or below, by the corner.
            (float_at(Corner::TopLeft, Some(home)), vec![1, 2], Some((1, Some(tall))), Some(Place::Beside(1, Direction::Up))),
            (float_at(Corner::BottomLeft, None), vec![1, 2], Some((1, Some(tall))), Some(Place::Beside(1, Direction::Down))),
            // The pane it stood beside is gone from the tab (moved, closed, parked): beside the pane under it.
            (float_at(Corner::BottomRight, Some(home)), vec![1, 3], Some((3, Some(wide))), Some(Place::Beside(3, Direction::Right))),
            // A tab that is not in front knows the pane under the float but not its box: split across.
            (float_at(Corner::BottomLeft, None), vec![4, 5], Some((5, None)), Some(Place::Beside(5, Direction::Left))),
            // Nothing is known of what is under it: the first tiled pane, split across.
            (float_at(Corner::BottomLeft, None), vec![4, 5], None, Some(Place::Beside(4, Direction::Left))),
            // What is said to be under it is not tiled (a float): not that one.
            (float_at(Corner::BottomRight, None), vec![4], Some((7, Some(wide))), Some(Place::Beside(4, Direction::Right))),
            // No tiled pane: nothing to go beside.
            (float_at(Corner::BottomRight, None), vec![], None, None),
        ];
        for (n, (float, tiled, under, want)) in cases.into_iter().enumerate() {
            assert_eq!(return_place(&float, &tiled, under), want, "case {n}");
        }
    }

    #[test]
    fn where_a_pane_stood_is_the_pane_it_touched_and_its_side() {
        let columns = |a: Node, b: Node| Node::Split { axis: Axis::Columns, ratio: 0.5, placed: false, first: Box::new(a), second: Box::new(b) };
        let rows = |a: Node, b: Node| Node::Split { axis: Axis::Rows, ratio: 0.5, placed: false, first: Box::new(a), second: Box::new(b) };
        let leaf = Node::Leaf;
        assert_eq!(home_of(&leaf(1), 1), None);
        assert_eq!(home_of(&columns(leaf(1), leaf(2)), 2), Some((1, Direction::Right)));
        assert_eq!(home_of(&columns(leaf(1), leaf(2)), 1), Some((2, Direction::Left)));
        assert_eq!(home_of(&rows(leaf(1), leaf(2)), 2), Some((1, Direction::Down)));
        // Next to a split: the leaf of the sibling that touches it (the right end of the left half, the left end of the right half).
        let tree = columns(rows(leaf(1), leaf(2)), leaf(3));
        assert_eq!(home_of(&tree, 3), Some((2, Direction::Right)));
        let tree = columns(leaf(3), rows(leaf(1), leaf(2)));
        assert_eq!(home_of(&tree, 3), Some((1, Direction::Left)));
        // Deeper: the split it is in decides.
        let tree = columns(leaf(1), rows(leaf(2), leaf(3)));
        assert_eq!(home_of(&tree, 3), Some((2, Direction::Down)));
        assert_eq!(home_of(&tree, 9), None);
    }

    #[test]
    fn the_inner_edges_move_with_the_pointer_and_the_size_is_held_between_the_least_and_half() {
        let before = (380.0, 238.0);
        // A float at the right grows to the left: the pointer going left by 100 makes it 100 wider.
        let size = resized(area(), Corner::BottomRight, before, Grip::Corner, -100.0, -50.0);
        assert_eq!(size, Size { w: 480.0 / 1000.0, h: 288.0 / 700.0 });
        // At the left it grows to the right, at the top downwards.
        let size = resized(area(), Corner::TopLeft, before, Grip::Corner, 20.0, 30.0);
        assert_eq!(size, Size { w: 0.4, h: 268.0 / 700.0 });
        // An edge changes one way only.
        let across = resized(area(), Corner::BottomRight, before, Grip::Across, -100.0, 90.0);
        assert_eq!(across.h, 238.0 / 700.0);
        assert_eq!(across.w, 0.48);
        let down = resized(area(), Corner::BottomRight, before, Grip::Down, 90.0, -62.0);
        assert_eq!(down.w, 0.38);
        assert_eq!(down.h, 300.0 / 700.0);
        // Never under the least, never over half.
        // Mended to the new fact (rule 8, zone S9 of the Rex pass): 240 across, no longer 260.
        let least = resized(area(), Corner::BottomRight, before, Grip::Corner, 400.0, 400.0);
        assert_eq!((least.w * 1000.0, least.h * 700.0), (240.0, 150.0));
        // And the most is 55 per cent across and 60 down, no longer half each way (the same mend; read to a millionth, since a share is a divided f32).
        let most = resized(area(), Corner::BottomRight, before, Grip::Corner, -900.0, -900.0);
        assert!((most.w - MAX_W_SHARE).abs() < 1e-6 && (most.h - MAX_H_SHARE).abs() < 1e-6, "{most:?}");
    }

    #[test]
    fn a_float_is_see_through_only_while_it_covers_the_typing_line_and_a_key_was_just_typed() {
        let float = Rect::new(600.0, 400.0, 380.0, 238.0);
        assert!(covers(float, Rect::new(500.0, 600.0, 400.0, 30.0)));
        assert!(!covers(float, Rect::new(0.0, 600.0, 500.0, 30.0)));
        assert!(!covers(float, Rect::new(500.0, 100.0, 400.0, 30.0)));
        assert_eq!(clearness(true, Some(100)), SEE_THROUGH);
        assert_eq!(clearness(true, Some(SEE_THROUGH_MS)), 1.0);
        assert_eq!(clearness(true, None), 1.0);
        assert_eq!(clearness(false, Some(100)), 1.0);
    }

    #[test]
    fn the_next_corner_goes_clockwise_through_all_four_and_comes_back_to_where_it_began() {
        let round: Vec<Corner> = std::iter::successors(Some(Corner::TopLeft), |corner| Some(corner.next_clockwise())).take(5).collect();
        assert_eq!(round, [Corner::TopLeft, Corner::TopRight, Corner::BottomRight, Corner::BottomLeft, Corner::TopLeft]);
        // Each corner follows exactly one other, so a float that is moved on and on never skips a corner and never stands in two.
        let mut follows: Vec<&str> = Corner::ALL.into_iter().map(|corner| corner.next_clockwise().word()).collect();
        follows.sort_unstable();
        let mut all: Vec<&str> = Corner::ALL.into_iter().map(Corner::word).collect();
        all.sort_unstable();
        assert_eq!(follows, all);
    }
}
