//! The window's cards as Rex Beta lays them (`design33_glass_like_rex` for the Glass, `design34_classic_the_same_rounds` for Classic; his words of 2026-11-11, after design31's three ways:
//! "посмотри как у рекса сделано", and over the picture of Classic: "первая картинка это гласс, тут все ок с раундами. вторая картинка классик, видно проблемы что были в глассе с раундами"):
//! ONE gutter of ground round every card, a round corner on all four of its corners, and no row of the window over it. Measured on a Rex Beta window (2x captures, in points): the card
//! stands 8 under the window's top, 8 from its right edge and its foot, and with the list away 8 from its left; two cards beside each other have 8 between them; the list's own column is
//! the ground and the card's left edge is the list's right edge; every corner is 10 (`CARD_RADIUS`), so the card is concentric with the window's own corner of about 18 (10 and the gutter
//! of 8). In a Light Glass the card has no outline at all, only a fill one step off the ground; in Dark one hairline round it. Every card has its line on every side and its round corner
//! at every corner, wherever it stands. This module is the arithmetic of it, with no drawing: how much ground the cards leave at the window's sides and foot and between each other
//! (`Margins`).
//!
//! These are the PLACES of the cards, not their material: every window has them, a Mac's and a Windows' alike (`Workspace::rex_geometry`, since build324 for Windows, his A937a), in either
//! interface style, and what the style changes is the fill, the line and the lift of a card (`Workspace::glass_cards`). The ground of a rim of `INSET` (12 points) all round and a `GAP` (8) beside a
//! panel (`GROUND`) is what a window draws before its first frame and the window that draws no card, and what `rex_geometry` would give back to Windows if it said no.

use super::*;
use crate::design::GLASS_GUTTER;
use crate::layout::Rect;
use crate::sidebar::Edges;

/// How much ground the cards leave between them and the window's left, right and bottom edge, and between a panel and the panes beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Margins {
    pub(super) left: f32,
    pub(super) right: f32,
    pub(super) bottom: f32,
    /// Between a panel (Sessions, Files and Changes) and the panes beside it, and between two panes.
    pub(super) between: f32,
}

/// How far under the window's top the middle of the head of a card at the top stands: the gutter, the one point of the card's line that the head stands inside
/// (`one_row::PANE_EDGE`) and half the head. The window's buttons stand on this line: the lights, the buttons of the list's first row, and the bar's buttons over the head.
pub(super) fn head_middle() -> f32 {
    GLASS_GUTTER + super::one_row::PANE_EDGE + crate::design::pane_head().height / 2.0
}

/// What every card had round it before Rex's gutter: a rim of `INSET` at each side and the foot, and a `GAP` beside a panel. A window of Windows kept it until build324; now it is what a
/// window with no card to lay (`Surface::GROUND`) has, and what a window that is not laid as Rex's would have (`Margins::of(false, ..)`).
pub(super) const GROUND: Margins = Margins { left: INSET, right: INSET, bottom: INSET, between: GAP };

impl Margins {
    /// The margins of a window whose list stands at `edges`. `rex` is a window laid as Rex Beta's is (`Workspace::rex_geometry`: every window, in either interface style): the one gutter
    /// (`design::GLASS_GUTTER`, 8) at the foot, between cards and at each side where no list stands; at a side where the list stands none, because the list's own column is the ground and the
    /// card's edge is its edge (the column keeps its own rim of `sidebar::INSET` for its rows, so the card is 8 from the rows as it is 8 from everything else). Any other window keeps its cards on `GROUND`.
    pub(super) fn of(rex: bool, edges: Edges) -> Margins {
        if !rex {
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

/// What the cards of a window are laid out in, as `render` works it out once a frame and the cards read: the area the panes lie in and the margins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Surface {
    pub(super) panes: Rect,
    pub(super) margins: Margins,
}

impl Surface {
    /// What a window of cards on a ground is (a window before its first frame, and the window that draws no card): the rim all round.
    pub(super) const GROUND: Surface = Surface { panes: Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }, margins: GROUND };
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Edges = Edges { left: 220.0, right: 0.0 };
    const RIGHT: Edges = Edges { left: 0.0, right: 220.0 };
    const NONE: Edges = Edges { left: 0.0, right: 0.0 };

    /// design34: Classic took the gutter of the Glass (it kept this rim, "as it always was", until then), and build324 gave it to Windows (his A937a), so the ground is what a window laid as
    /// Rex's is not (`Margins::of(false, ..)`, which no window asks any more) and the window that draws no card. Mended to the new fact over the line (rule 8): the test was
    /// `a_window_of_windows_keeps_the_rim_of_twelve_points_all_round`; the table is the same and a window of Windows no longer has it (`head_row_tests`).
    #[test]
    fn the_rim_of_twelve_points_all_round_is_the_ground_of_a_window_that_is_not_laid_as_rexs_is() {
        for edges in [LEFT, RIGHT, NONE] {
            assert_eq!(Margins::of(false, edges), GROUND, "the ground is the same wherever the list is");
        }
        assert_eq!(GROUND, Margins { left: 12.0, right: 12.0, bottom: 12.0, between: 8.0 });
    }

    #[test]
    fn a_window_of_a_mac_has_one_gutter_of_eight_everywhere_but_beside_a_list_where_the_card_touches_the_lists_edge() {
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
}
