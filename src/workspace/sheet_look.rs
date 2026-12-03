//! The sheet look of the panes, drawn (b3440; the arithmetic is `design/sheet.rs`, the choice is `pane_surface`): the panes of a tab as ONE surface cut by thin lines, Rex Beta's
//! second look beside its cards. The tree is laid out with no gap (`pane_gap`), a pane is a card that is round only at the corners that are the sheet's own and has no line and no
//! lift of its own (`card_shape`), and the sheet lays what a card lays for itself once for the whole of it: its lift under the panes, and over them the line of a card round its edge
//! and a line on every seam that a hand takes hold of where the gap of two cards was (`sheet_over`). A float, a panel and a pane of another tab stay cards.
//!
//! The line round the pane that has the keyboard is drawn over all of it as a ring of the pane's own corners (`focus_border`), whichever line was chosen, because a pane of a sheet has
//! no border of its own to make it. The ring of a pane whose agent ended (`ring_radii`) and the backdrop of a Thread (`ChatView::set_card_radii`, told in `pane_body`) have the pane's own corners too,
//! each less the point that the card's line takes.

use super::*;
use crate::design::continuous::Radii;
use crate::design::sheet;
use crate::design::skin::Skin;
use crate::design::{Form, Shaped};

/// How the card of one pane is made: the radius of each of its corners, and whether it has a line round it and a lift of its own (a card does; a pane of a sheet has neither, the sheet
/// has them once for the whole).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shape {
    pub(super) radii: Radii,
    pub(super) alone: bool,
}

impl Shape {
    /// A card on its own: round at all four corners, with its line and its lift.
    pub(super) const CARD: Shape = Shape { radii: Radii::all(Form::Card.corner().points()), alone: true };

    /// The radii in the pixels that a skin takes: the points of the window made the window's own size (`scale::px`).
    pub(super) fn skin(self) -> Skin {
        Skin::with_radii(scaled(self.radii))
    }
}

/// The radii of a card in the pixels that a skin takes.
pub(super) fn scaled(radii: Radii) -> Radii {
    let pixels = |radius: f32| f32::from(px(radius));
    Radii { top_left: pixels(radii.top_left), top_right: pixels(radii.top_right), bottom_right: pixels(radii.bottom_right), bottom_left: pixels(radii.bottom_left) }
}

/// A box with the corners of `radii`, each its own, as a card's box has its corners.
pub(super) fn rounded_by<E: Styled>(element: E, radii: Radii) -> E {
    element.rounded_tl(px(radii.top_left)).rounded_tr(px(radii.top_right)).rounded_br(px(radii.bottom_right)).rounded_bl(px(radii.bottom_left))
}

/// The corners of what a card holds, which lies inside the card's one point of border: each corner of the card less that point, so that the box that clips what the card holds runs concentric with the
/// card's edge. The card's own box does not clip: GPUI Fast, the renderer that ships, clips a rounded box that hides its overflow at its PADDING edge, whatever the colour of its border, which took
/// the card's line (a skin laid over the border, `design::skin`) away from every window of the app while the renderer of the scripts and the tests, which clips the whole box, drew it (his A1085g).
pub(super) fn inside_the_border(radii: Radii) -> Radii {
    let inside = |radius: f32| (radius - 1.0).max(0.0);
    Radii { top_left: inside(radii.top_left), top_right: inside(radii.top_right), bottom_right: inside(radii.bottom_right), bottom_left: inside(radii.bottom_left) }
}

/// How much room a split of the panes of a tab leaves between its two sides: the gutter of the cards, and none on a sheet.
pub(super) fn pane_gap() -> f32 {
    sheet::pane_gap(GAP)
}

impl Workspace {
    /// The room the sheet fills: the area that the tree of the tab in front was laid out in for this frame (`Surface::panes`), whatever a file that is read beside a Thread has taken from
    /// the one pane that asked for it.
    fn sheet_area(&self) -> Rect {
        self.surface.get().panes
    }

    /// The shape of the card of the pane `id`: a card on its own where the panes are cards and for a pane that is not of the tree (a float), and on a sheet the corners that are the
    /// sheet's.
    pub(super) fn card_shape(&self, id: PaneId) -> Shape {
        if !sheet::on() {
            return Shape::CARD;
        }
        let Some(rect) = self.layout.rect_of(id) else {
            return Shape::CARD;
        };
        Shape { radii: sheet::corners(rect, self.sheet_area(), Form::Card.corner().points()), alone: false }
    }

    /// The corners of the box that a pane is in while it moves (`zoom`, `split_motion`): those of the place it is going to.
    pub(super) fn card_radii(&self, id: PaneId) -> Radii {
        self.card_shape(id).radii
    }

    /// What the sheet lays under the panes: the lift of the whole of it (Classic's: `pane_fade::lift`, which the Glass has none of), one shadow round the sheet's edge where each card
    /// of the other look has its own. Nothing on cards.
    pub(super) fn sheet_under(&self, panes: &[(PaneId, Rect)]) -> Vec<gpui_kit::AnyElement> {
        if !sheet::on() || panes.is_empty() {
            return Vec::new();
        }
        let area = self.sheet_area();
        let lift = pane_fade::lift(&self.theme, 0.0);
        if lift.is_empty() {
            return Vec::new();
        }
        let lift = div().absolute().left(px(area.x)).top(px(area.y)).w(px(area.w)).h(px(area.h)).shaped(Form::Card).shadow(lift);
        vec![probe::named(lift, || "sheet-lift".to_string()).into_any_element()]
    }

    /// Whether the floats of the tab in front are docked into its tree for this frame (`render`: a tab narrower than a float can be takes them in): a pane of the layout that the tab's own
    /// tree has no leaf for. A divider of that tree is not the tab's to drag, so none is drawn for it, as on cards.
    fn tree_is_docked(&self) -> bool {
        let Some(tab) = self.tabs.get(self.active) else {
            return false;
        };
        let leaves = tab.root.leaves();
        self.layout.panes.iter().any(|(id, _)| !leaves.contains(id))
    }

    /// What the sheet lays over the panes: a line on every seam that a hand takes hold of (`render_sheet_divider`), and the line of a card round the whole of it (none where a card has
    /// none: a Light look of the Glass, `card_has_outline`). Nothing on cards. The same layout that the panes were drawn in says where the seams are, and the seams wait while a pane
    /// is in a box on its way (`at_rest`) and while the floats are docked.
    pub(super) fn sheet_over(&self, at_rest: bool, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let layout = &self.layout;
        // Not while the Board is in front: it covers the sheet, and its line and its seams would show in the row above the Board, where the Board begins under the heads.
        if !sheet::on() || layout.panes.is_empty() || self.overview.is_some() {
            return Vec::new();
        }
        let area = self.sheet_area();
        let colour = sheet::line_colour(&self.theme, self.config.sheet_line_tone);
        let mut over = Vec::with_capacity(layout.dividers.len() + 1);
        if at_rest && !self.tree_is_docked() {
            for (index, divider) in layout.dividers.iter().enumerate() {
                over.push(self.render_sheet_divider(index, divider, area, colour, cx));
            }
        }
        if self.card_has_outline() {
            let ring = div()
                .absolute()
                .left(px(area.x))
                .top(px(area.y))
                .w(px(area.w))
                .h(px(area.h))
                .child(Skin::new(px(Form::Card.corner().points())).ring(crate::design::card_line(&self.theme), gpui_kit::px(1.0)).element());
            over.push(probe::named(ring, || "sheet-ring".to_string()).into_any_element());
        }
        over
    }

    /// A seam of the sheet: the line on it, and the strip over the two panes beside it that takes hold of it (`design::sheet::grip_rect`), which has the cursor of the divider's axis and
    /// blocks what is under it but the wheel, so a pane never takes the press that is the divider's. A press is what a press on the gap of two cards is (`divider_mouse_down`: a drag, or a double press
    /// that makes the two sides even). The line takes the colour of a hand that is on it, as the pill of a gap does.
    fn render_sheet_divider(&self, index: usize, divider: &Divider, area: Rect, colour: Hsla, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let grip = sheet::grip_rect(divider, area, self.divider_reach(divider.axis));
        let line = sheet::line_rect(divider, area, self.config.sheet_lines, crate::design::GLASS_GUTTER);
        let group = SharedString::from(format!("sheet-divider-{index}"));
        let (axis, path, parent) = (divider.axis, divider.path.clone(), divider.parent);
        let seam = probe::named(
            div()
                .absolute()
                .left(px(line.x - grip.x))
                .top(px(line.y - grip.y))
                .w(px(line.w))
                .h(px(line.h))
                .bg(colour)
                .group_hover(group.clone(), |style| style.bg(theme.text_faint)),
            move || format!("sheet-line-{index}"),
        );
        let strip = div()
            .id(("sheet-divider", index))
            .group(group)
            .absolute()
            .left(px(grip.x))
            .top(px(grip.y))
            .w(px(grip.w))
            .h(px(grip.h))
            .block_mouse_except_scroll()
            .when(axis == Axis::Columns, |this| this.cursor_col_resize())
            .when(axis == Axis::Rows, |this| this.cursor_row_resize())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.divider_mouse_down(path.clone(), axis, parent, event.click_count, cx);
                }),
            )
            // What blocks the mouse is over the window's own listeners for a move and a release, which wait for the pointer to be where nothing blocks: while it is on the strip they would not
            // run, and a drag would go by steps of the strip's width and a release on it would not end it. The strip carries them itself.
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| this.drag_divider(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.drag.take().is_some() {
                        this.touch(cx);
                        cx.notify();
                    }
                }),
            )
            .child(seam);
        probe::named(strip, move || format!("sheet-divider-{index}")).into_any_element()
    }
}
