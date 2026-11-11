//! The window's cards as ONE surface in the Glass (`design31_glass_one_surface`; his words of 2026-11-11: "вижу в ui кривые границы хедеров и блоков в гласс режиме. и вот
//! внизу оно раунд обрезано, а сверху упирается прям в шапку"). Cursor's glass has no ring of ground round its card: the card is one surface that goes on to the window's right
//! and bottom edge, with one hairline at the side where the list's ground ends, and the only round corner at the window's foot is the window's own.
//!
//! This is the arithmetic of it, with no drawing: how much ground the cards leave at the window's sides (`Margins`: 12 points all round, which is what every look had until
//! now and what Classic keeps; in the Glass only where a list stands, since the list's own colour is the ground there), and what each side of a card meets (`Sides`): a side
//! that meets the ground keeps its line, and a corner is round only where the two sides that meet in it both have one, so a card that goes on to the window's edge has no line
//! and no round corner there, and a card laid against a panel has ONE line between them, the panel's.

use super::*;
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
    /// Between a panel (Sessions, Files and Changes) and the panes beside it.
    pub(super) between: f32,
}

/// What every look had round its cards before the Glass was one surface: a rim of `INSET` at each side and the foot, and a `GAP` beside a panel. Classic and a window of
/// Windows keep it.
pub(super) const GROUND: Margins = Margins { left: INSET, right: INSET, bottom: INSET, between: GAP };

impl Margins {
    /// The margins of a window whose list stands at `edges`. `flush` is the Glass: the cards go on to the window's right and bottom edge and lie against a panel with no ground
    /// between. Where a list stands (at either edge) the 12 points beside it stay, because they are the list's own ground and the card's line is the one that ends it.
    pub(super) fn of(flush: bool, edges: Edges) -> Margins {
        if !flush {
            return GROUND;
        }
        let beside = |list: f32| if list > 0.0 { INSET } else { 0.0 };
        Margins { left: beside(edges.left), right: beside(edges.right), bottom: 0.0, between: 0.0 }
    }

    /// How much of a window `avail` wide (less the list) the cards' side margins take.
    pub(super) fn across(self) -> f32 {
        self.left + self.right
    }
}

/// What a side of a card meets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge {
    /// Ground: the rim, the list, the gap between two cards. The card draws its line there.
    Line,
    /// Something that goes on: the window's own edge, the row of a head above the card, a panel that has the one line between it and the card. No line, no round corner.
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
    /// A card with a line on every side: what a card was everywhere before.
    pub(super) const ALL: Sides = Sides { top: Edge::Line, right: Edge::Line, bottom: Edge::Line, left: Edge::Line };

    /// The same card with its top gone into a row above it (the tests build the pane that `Surface::pane` gives with a row this way).
    #[cfg(test)]
    pub(super) fn joined_on_top(self) -> Sides {
        Sides { top: Edge::Flush, ..self }
    }

    /// A corner is round where both of its sides have a line: the line turns the corner. Where one of them goes on to the window's edge (or into the row above) the corner is
    /// square, and the window's own mask is what rounds it at the foot.
    pub(super) fn round(self) -> Round {
        let line = |edge: Edge| edge == Edge::Line;
        Round {
            top_left: line(self.top) && line(self.left),
            top_right: line(self.top) && line(self.right),
            bottom_right: line(self.bottom) && line(self.right),
            bottom_left: line(self.bottom) && line(self.left),
        }
    }

    /// Whether any corner is round (the tests ask it of a card that is a rectangle with one line).
    #[cfg(test)]
    pub(super) fn any_round(self) -> bool {
        let round = self.round();
        round.top_left || round.top_right || round.bottom_right || round.bottom_left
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
    /// holds stands where it stood (`PANE_EDGE`): a side that goes on to the window's edge, or into the row above, takes no room for a line.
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

/// What the cards of a window are laid out in, as `render` works it out once a frame and the cards read: the area the panes lie in, the margins, the panels that are drawn,
/// and whether the cards begin at the window's top edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Surface {
    /// Whether the window is one surface (the Glass): false is every card on a ground, as Classic is.
    pub(super) flush: bool,
    pub(super) panes: Rect,
    pub(super) margins: Margins,
    /// The widths of the panels that are drawn: Sessions at the left, Files and Changes at the right.
    pub(super) docks: (f32, f32),
    /// Whether the cards begin at the window's top edge (a window in one row, or the heads in the bar's row).
    pub(super) top_flush: bool,
}

impl Surface {
    /// What a window of cards on a ground is (Classic): every side a line, as the cards were before.
    pub(super) const GROUND: Surface =
        Surface { flush: false, panes: Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }, margins: GROUND, docks: (0.0, 0.0), top_flush: false };

    /// The sides of the card of a pane at `rect` in a tab laid out in `self.panes`. A side that has another pane on it keeps its line (the gap is ground); one that is the
    /// area's edge meets what the area meets there. `row` says the head stands in the bar's row, so the top of a card that is in the top row is the row.
    pub(super) fn pane(&self, rect: Rect, row: bool) -> Sides {
        let area = self.panes;
        let top = if rect.y > area.y + SAME {
            Edge::Line
        } else if row || (self.flush && self.top_flush) {
            Edge::Flush
        } else {
            Edge::Line
        };
        if !self.flush {
            return Sides { top, ..Sides::ALL };
        }
        let left = if rect.x > area.x + SAME {
            Edge::Line
        } else if self.docks.0 > 0.0 || self.margins.left <= 0.0 {
            Edge::Flush
        } else {
            Edge::Line
        };
        let right = if rect.right() < area.right() - SAME {
            Edge::Line
        } else if self.docks.1 > 0.0 || self.margins.right <= 0.0 {
            Edge::Flush
        } else {
            Edge::Line
        };
        let bottom = if rect.bottom() < area.bottom() - SAME || self.margins.bottom > 0.0 { Edge::Line } else { Edge::Flush };
        Sides { top, right, bottom, left }
    }

    /// The radii (top left, top right, bottom right, bottom left) of the box of a card on its way from `from` to `to`, `done` of the way (0 to 1): each corner goes from what it
    /// is at the start to what it is at the end, so a card that is going on to the window's edge (a zoom) loses its round corner there as it arrives, and is not square for the
    /// whole move or round until its last frame.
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

    /// The sides of the Sessions panel (`left`) or of the Files and Changes panel. A panel draws the one line between itself and the panes, so its inner side is always a line;
    /// its outer side is a line where the list's ground is and goes on to the window's edge where there is none. Its foot goes on to the window's edge as the panes' does.
    pub(super) fn dock(&self, at_left: bool) -> Sides {
        if !self.flush {
            return Sides::ALL;
        }
        let outer = |margin: f32| if margin > 0.0 { Edge::Line } else { Edge::Flush };
        let top = if self.top_flush { Edge::Flush } else { Edge::Line };
        let bottom = if self.margins.bottom > 0.0 { Edge::Line } else { Edge::Flush };
        if at_left {
            Sides { top, right: Edge::Line, bottom, left: outer(self.margins.left) }
        } else {
            Sides { top, right: outer(self.margins.right), bottom, left: Edge::Line }
        }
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
    fn the_glass_goes_on_to_the_foot_and_has_ground_only_where_a_list_stands() {
        assert_eq!(Margins::of(true, LEFT), Margins { left: INSET, right: 0.0, bottom: 0.0, between: 0.0 });
        assert_eq!(Margins::of(true, RIGHT), Margins { left: 0.0, right: INSET, bottom: 0.0, between: 0.0 });
        assert_eq!(Margins::of(true, NONE), Margins { left: 0.0, right: 0.0, bottom: 0.0, between: 0.0 }, "a list that is put away leaves the card the whole window");
    }

    fn surface(flush: bool, edges: Edges, docks: (f32, f32), top_flush: bool) -> Surface {
        let margins = Margins::of(flush, edges);
        Surface { flush, panes: Rect::new(edges.left + margins.left, 44.0, 800.0, 600.0), margins, docks, top_flush }
    }

    #[test]
    fn a_card_that_goes_on_to_the_window_has_no_line_and_no_round_corner_there() {
        let one = surface(true, LEFT, (0.0, 0.0), false);
        let sides = one.pane(one.panes, true);
        assert_eq!(sides, Sides { top: Edge::Flush, right: Edge::Flush, bottom: Edge::Flush, left: Edge::Line }, "only the side where the list's ground ends has its line");
        assert!(!sides.any_round(), "a card that is a rectangle with one line has no round corner: the window's own mask rounds its foot");
    }

    #[test]
    fn with_the_list_put_away_the_card_is_the_whole_window() {
        let away = surface(true, NONE, (0.0, 0.0), true);
        assert_eq!(away.pane(away.panes, false), Sides { top: Edge::Flush, right: Edge::Flush, bottom: Edge::Flush, left: Edge::Flush });
    }

    #[test]
    fn a_list_at_the_right_is_the_same_in_a_mirror() {
        let right = surface(true, RIGHT, (0.0, 0.0), false);
        assert_eq!(right.pane(right.panes, false), Sides { top: Edge::Line, right: Edge::Line, bottom: Edge::Flush, left: Edge::Flush });
    }

    #[test]
    fn classic_cards_keep_a_line_on_every_side_but_a_top_that_is_a_row() {
        let classic = surface(false, LEFT, (0.0, 0.0), false);
        assert_eq!(classic.pane(classic.panes, false), Sides::ALL);
        assert_eq!(classic.pane(classic.panes, true), Sides::ALL.joined_on_top());
        assert!(Sides::ALL.round().top_left && Sides::ALL.round().bottom_right, "a card with a line on every side is round at every corner");
        let joined = Sides::ALL.joined_on_top().round();
        assert!(!joined.top_left && !joined.top_right && joined.bottom_left && joined.bottom_right, "a card joined to its row is square on top and round at the foot, as it was");
    }

    #[test]
    fn two_panes_beside_each_other_keep_the_line_of_the_gap_between_them() {
        let two = surface(true, LEFT, (0.0, 0.0), false);
        let (left, right) = (Rect::new(two.panes.x, 44.0, 396.0, 600.0), Rect::new(two.panes.x + 404.0, 44.0, 396.0, 600.0));
        assert_eq!(two.pane(left, true).right, Edge::Line);
        assert_eq!(two.pane(right, true).left, Edge::Line);
        assert_eq!(two.pane(right, true).right, Edge::Flush, "the window's edge");
    }

    #[test]
    fn a_panel_draws_the_one_line_between_itself_and_the_panes() {
        let both = surface(true, LEFT, (260.0, 280.0), false);
        assert_eq!(both.pane(both.panes, true).left, Edge::Flush, "the panel at the left has the line");
        assert_eq!(both.pane(both.panes, true).right, Edge::Flush, "and so does the panel at the right");
        assert_eq!(both.dock(true), Sides { top: Edge::Line, right: Edge::Line, bottom: Edge::Flush, left: Edge::Line }, "Sessions: ground at its left (the list), the line to the panes, the foot goes on");
        assert_eq!(both.dock(false), Sides { top: Edge::Line, right: Edge::Flush, bottom: Edge::Flush, left: Edge::Line }, "Files: the line to the panes, and the window's own edge at its right");
    }

    #[test]
    fn a_panel_in_a_window_in_one_row_has_no_ground_anywhere() {
        let row = surface(true, NONE, (260.0, 280.0), true);
        assert_eq!(row.dock(true), Sides { top: Edge::Flush, right: Edge::Line, bottom: Edge::Flush, left: Edge::Flush });
        assert_eq!(row.dock(false), Sides { top: Edge::Flush, right: Edge::Flush, bottom: Edge::Flush, left: Edge::Line });
    }
}
