//! The window's cards as the Glass lays them (`design33_glass_like_rex`; his words of 2026-11-11, after design31's three ways: "посмотри как у рекса сделано"): ONE gutter of ground
//! round every card, a round corner on all four of its corners, and no row of the window over it. Measured on a Rex Beta window (2x captures, in points): the card stands 8 under
//! the window's top, 8 from its right edge and its foot, and with the list away 8 from its left; two cards beside each other have 8 between them; the list's own column is the ground
//! and the card's left edge is the list's right edge; every corner is 10, so the card is concentric with the window's own corner of about 18 (10 and the gutter of 8). In Light the card
//! has no outline at all, only a fill one step off the ground; in Dark one hairline round it. This module is the arithmetic of it, with no drawing: how much ground the cards leave at the
//! window's sides and foot and between each other (`Margins`), and what each side of a card meets (`Sides`).
//!
//! Classic is what it always was: a rim of `INSET` (12 points) all round the cards and a `GAP` (8) beside a panel, a line on every side, and, where the head of a pane stands in the bar's
//! row (`head_row.rs`), a top that is that row. A window of Windows keeps it too: its caption lays a ground of its own under everything (`caption.rs`).

use super::*;
use crate::design::GLASS_GUTTER;
use crate::layout::Rect;
use crate::sidebar::Edges;

/// How close two edges are to be called one: half a point.
const SAME: f32 = 0.5;

/// How much ground the cards leave between them and the window's left, right and bottom edge, and between a panel and the panes beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Margins {
    pub(super) left: f32,
    pub(super) right: f32,
    pub(super) bottom: f32,
    /// Between a panel (Sessions, Files and Changes) and the panes beside it, and between two panes.
    pub(super) between: f32,
}

/// How far under the window's top the middle of the head of a card at the top stands in the Glass: the gutter, the one point of the card's line that the head stands inside
/// (`one_row::PANE_EDGE`) and half the head. The window's buttons stand on this line: the lights, the buttons of the list's first row, and the bar's buttons over the head.
pub(super) fn head_middle() -> f32 {
    GLASS_GUTTER + super::one_row::PANE_EDGE + crate::design::pane_head().height / 2.0
}

/// What every card had round it before the Glass took Rex's gutter: a rim of `INSET` at each side and the foot, and a `GAP` beside a panel. Classic and a window of Windows keep it.
pub(super) const GROUND: Margins = Margins { left: INSET, right: INSET, bottom: INSET, between: GAP };

impl Margins {
    /// The margins of a window whose list stands at `edges`. `glass` is the Glass of a Mac: the one gutter (`design::GLASS_GUTTER`, 8) at the foot, between cards and at each side where
    /// no list stands; at a side where the list stands none, because the list's own column is the ground and the card's edge is its edge (the column keeps its own rim of
    /// `sidebar::INSET` for its rows, so the card is 8 from the rows as it is 8 from everything else).
    pub(super) fn of(glass: bool, edges: Edges) -> Margins {
        if !glass {
            return GROUND;
        }
        let beside = |list: f32| if list > 0.0 { 0.0 } else { GLASS_GUTTER };
        Margins { left: beside(edges.left), right: beside(edges.right), bottom: GLASS_GUTTER, between: GLASS_GUTTER }
    }

    /// How much of a window `avail` wide (less the list) the cards' side margins take.
    pub(super) fn across(self) -> f32 {
        self.left + self.right
    }
}

/// What a side of a card meets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge {
    /// Ground: the rim, the list, the gap between two cards. The card draws its line there (in the Glass the colour of the line says whether it is seen: `Workspace::card_line`).
    Line,
    /// Something that goes on: the row of a head above the card in Classic, which is the card's top (`head_row.rs`). No line, no round corner.
    Flush,
}

/// The four sides of a card, as it draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sides {
    pub(super) top: Edge,
    pub(super) right: Edge,
    pub(super) bottom: Edge,
    pub(super) left: Edge,
}

/// Which corners of a card are round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Round {
    pub(super) top_left: bool,
    pub(super) top_right: bool,
    pub(super) bottom_right: bool,
    pub(super) bottom_left: bool,
}

impl Sides {
    /// A card with a line on every side and a round corner at every corner: what a card is in the Glass, wherever it stands, and what it was everywhere before.
    pub(super) const ALL: Sides = Sides { top: Edge::Line, right: Edge::Line, bottom: Edge::Line, left: Edge::Line };

    /// The same card with its top gone into a row above it (the tests build the pane that `Surface::pane` gives with a row this way).
    #[cfg(test)]
    pub(super) fn joined_on_top(self) -> Sides {
        Sides { top: Edge::Flush, ..self }
    }

    /// A corner is round where both of its sides have a line: the line turns the corner. Where one of them goes into the row above, the corner is square.
    pub(super) fn round(self) -> Round {
        let line = |edge: Edge| edge == Edge::Line;
        Round {
            top_left: line(self.top) && line(self.left),
            top_right: line(self.top) && line(self.right),
            bottom_right: line(self.bottom) && line(self.right),
            bottom_left: line(self.bottom) && line(self.left),
        }
    }

    /// `element` rounded by `radius` at the corners that are round, and square at the others.
    pub(super) fn rounded<E: Styled>(self, radius: f32, element: E) -> E {
        let round = self.round();
        let radius = px(radius);
        let mut element = element;
        if round.top_left {
            element = element.rounded_tl(radius);
        }
        if round.top_right {
            element = element.rounded_tr(radius);
        }
        if round.bottom_right {
            element = element.rounded_br(radius);
        }
        if round.bottom_left {
            element = element.rounded_bl(radius);
        }
        element
    }

    /// `element` rounded by `radius` at the top corners that are round, and square at the others: a head that is the top of its card.
    pub(super) fn rounded_top<E: Styled>(self, radius: f32, element: E) -> E {
        let round = self.round();
        let radius = px(radius);
        let element = if round.top_left { element.rounded_tl(radius) } else { element };
        if round.top_right { element.rounded_tr(radius) } else { element }
    }

    /// `element` with a border of one real point on each side that has a line, and on each side that has none the point the line would take kept as padding, so that what the card
    /// holds stands where it stood (`PANE_EDGE`): a side that goes into the row above takes no room for a line.
    pub(super) fn bordered<E: Styled>(self, element: E) -> E {
        let edge = px(super::one_row::PANE_EDGE);
        let element = match self.top {
            Edge::Line => element.border_t_1(),
            Edge::Flush => element.border_t_0().pt(edge),
        };
        let element = match self.right {
            Edge::Line => element.border_r_1(),
            Edge::Flush => element.border_r_0().pr(edge),
        };
        let element = match self.bottom {
            Edge::Line => element.border_b_1(),
            Edge::Flush => element.border_b_0().pb(edge),
        };
        match self.left {
            Edge::Line => element.border_l_1(),
            Edge::Flush => element.border_l_0().pl(edge),
        }
    }
}

/// `element` with the four radii given, in the order top left, top right, bottom right, bottom left.
pub(super) fn with_radii<E: Styled>(element: E, radii: [f32; 4]) -> E {
    element.rounded_tl(px(radii[0])).rounded_tr(px(radii[1])).rounded_br(px(radii[2])).rounded_bl(px(radii[3]))
}

/// What the cards of a window are laid out in, as `render` works it out once a frame and the cards read: the area the panes lie in and the margins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Surface {
    pub(super) panes: Rect,
    pub(super) margins: Margins,
}

impl Surface {
    /// What a window of cards on a ground is (Classic): the rim all round.
    pub(super) const GROUND: Surface = Surface { panes: Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }, margins: GROUND };

    /// The sides of the card of a pane at `rect` in a tab laid out in `self.panes`: a line on every side, and a round corner at every corner, wherever the card stands (the gutter of
    /// the Glass is ground on all four sides, and so is Classic's rim). The one exception is Classic's top row: `row` says the head stands in the bar's row, so the top of a card that
    /// is in the top row is that row (`head_row.rs`, never asked in the Glass, which has no row over its cards where the heads stand in the bar).
    pub(super) fn pane(&self, rect: Rect, row: bool) -> Sides {
        if row && rect.y <= self.panes.y + SAME { Sides { top: Edge::Flush, ..Sides::ALL } } else { Sides::ALL }
    }

    /// The radii (top left, top right, bottom right, bottom left) of the box of a card on its way from `from` to `to`, `done` of the way (0 to 1): each corner goes from what it
    /// is at the start to what it is at the end.
    pub(super) fn corners_between(&self, from: Rect, to: Rect, done: f32, radius: f32) -> [f32; 4] {
        let (first, last) = (self.pane(from, false).round(), self.pane(to, false).round());
        let done = done.clamp(0.0, 1.0);
        let at = |start: bool, end: bool| {
            let (start, end) = (if start { radius } else { 0.0 }, if end { radius } else { 0.0 });
            start + (end - start) * done
        };
        [
            at(first.top_left, last.top_left),
            at(first.top_right, last.top_right),
            at(first.bottom_right, last.bottom_right),
            at(first.bottom_left, last.bottom_left),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Edges = Edges { left: 220.0, right: 0.0 };
    const RIGHT: Edges = Edges { left: 0.0, right: 220.0 };
    const NONE: Edges = Edges { left: 0.0, right: 0.0 };

    #[test]
    fn classic_keeps_the_rim_of_twelve_points_all_round() {
        for edges in [LEFT, RIGHT, NONE] {
            assert_eq!(Margins::of(false, edges), GROUND, "the ground is the same wherever the list is");
        }
        assert_eq!(GROUND, Margins { left: 12.0, right: 12.0, bottom: 12.0, between: 8.0 });
    }

    #[test]
    fn the_glass_has_one_gutter_of_eight_everywhere_but_beside_a_list_where_the_card_touches_the_lists_edge() {
        assert_eq!(GLASS_GUTTER, 8.0, "Rex Beta's, measured on a 2x capture");
        assert_eq!(Margins::of(true, LEFT), Margins { left: 0.0, right: 8.0, bottom: 8.0, between: 8.0 });
        assert_eq!(Margins::of(true, RIGHT), Margins { left: 8.0, right: 0.0, bottom: 8.0, between: 8.0 }, "a list at the right is the same in a mirror");
        assert_eq!(Margins::of(true, NONE), Margins { left: 8.0, right: 8.0, bottom: 8.0, between: 8.0 }, "a list that is put away leaves the card 8 on four sides");
    }

    #[test]
    fn the_gutter_and_the_cards_corner_make_the_curve_of_the_windows_own_corner() {
        // The window's corner is about 18; a card's is 10 and stands 8 in from it, so the two are concentric.
        assert_eq!(crate::design::R_CONTROL + GLASS_GUTTER, 18.0);
        assert_eq!(CARD_RADIUS, crate::design::R_CONTROL, "every card of the window has the one radius of a card on its own");
    }

    fn surface(glass: bool, edges: Edges) -> Surface {
        let margins = Margins::of(glass, edges);
        Surface { panes: Rect::new(edges.left + margins.left, if glass { 8.0 } else { 44.0 }, 800.0, 600.0), margins }
    }

    #[test]
    fn a_card_of_the_glass_has_a_line_and_a_round_corner_on_every_side_wherever_it_stands() {
        for edges in [LEFT, RIGHT, NONE] {
            let glass = surface(true, edges);
            let (whole, left, right) = (glass.panes, Rect::new(glass.panes.x, 8.0, 396.0, 600.0), Rect::new(glass.panes.x + 404.0, 8.0, 396.0, 600.0));
            for rect in [whole, left, right] {
                let sides = glass.pane(rect, false);
                assert_eq!(sides, Sides::ALL, "{rect:?}: the gutter is ground on all four sides, so all four have their line");
                let round = sides.round();
                assert!(round.top_left && round.top_right && round.bottom_right && round.bottom_left, "{rect:?}: and all four corners are round");
            }
        }
    }

    #[test]
    fn a_card_that_is_on_its_way_keeps_its_four_round_corners_for_the_whole_move() {
        let glass = surface(true, LEFT);
        let (from, to) = (Rect::new(glass.panes.x, 8.0, 396.0, 600.0), glass.panes);
        for done in [0.0, 0.3, 1.0] {
            assert_eq!(glass.corners_between(from, to, done, 10.0), [10.0; 4], "a zoom in the Glass goes from a card to a card: no corner goes square at the window's edge");
        }
    }

    #[test]
    fn classic_cards_keep_a_line_on_every_side_but_a_top_that_is_a_row() {
        let classic = surface(false, LEFT);
        assert_eq!(classic.pane(classic.panes, false), Sides::ALL);
        assert_eq!(classic.pane(classic.panes, true), Sides::ALL.joined_on_top());
        let below = Rect::new(classic.panes.x, classic.panes.y + 300.0, 800.0, 300.0);
        assert_eq!(classic.pane(below, true), Sides::ALL, "a card that is not in the top row has no row above it");
        assert!(Sides::ALL.round().top_left && Sides::ALL.round().bottom_right, "a card with a line on every side is round at every corner");
        let joined = Sides::ALL.joined_on_top().round();
        assert!(!joined.top_left && !joined.top_right && joined.bottom_left && joined.bottom_right, "a card joined to its row is square on top and round at the foot, as it was");
    }
}
