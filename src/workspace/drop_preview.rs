//! Where a carried pane would land, said by ONE box (`t2`, his word "драг энд дроп", Tern's drop box): the half of the pane that it would
//! take, or the middle of it where the two would change places, with a word on it. The box glides from zone to zone (`glide::DROP_BOX`, .14 s)
//! and comes in with a fade (`glide::DROP_IN`, .22 s); the pane that is carried is half as clear while it is (`glide::LIFT_DIM`).
//!
//! The four bands of `layout::edge_zones` stay what they were, the places that take a drop (`move_pane::drop_zones`), and the middle is the
//! fifth; what is shown here is the RESULT and not the band (a band is 30 per cent of the pane and the pane lands with half of it), and both
//! are read from the same fractions, so what is shown is what a drop does. The geometry is pure (`zone_in`, `box_of`) and pinned by
//! `drop_preview_tests.rs`; the window's part is `Look`, which holds the zone and the time it began.

use super::float::{Corner, model as float_model};
use super::glide::{self, DROP_BOX, DROP_IN, LIFT_DIM, LIFT_OPACITY};
use super::*;
use crate::design;
use crate::layout::{Side, edge_zones};
use crate::design::{Form, Shaped};

/// A place on a pane where a carried pane can be let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Zone {
    /// Against one side of the pane: the two share its room, and the carried one takes that half.
    Beside(Side),
    /// In its place: the two change places.
    Swap,
    /// In a corner of the pane: the carried pane pops out as a float, in the corner of the tab that is nearest to it (`float`).
    Float(Corner),
}

impl Zone {
    /// The one word that the box says.
    pub(super) fn word(self) -> &'static str {
        match self {
            Zone::Beside(Side::Left) => tr!("Left"),
            Zone::Beside(Side::Right) => tr!("Right"),
            Zone::Beside(Side::Up) => tr!("Top"),
            Zone::Beside(Side::Down) => tr!("Bottom"),
            Zone::Swap => tr!("Swap"),
            Zone::Float(_) => tr!("Float"),
        }
    }

    /// The word for the pane that is carried: a pane of the split that is let go over a corner of a pane floats (`Float`: the one word of `Float pane`, what the command and the head's button are called), and a
    /// float that is let go there stands in that corner (`Move here`): it is not floated out of a split a second time.
    pub(super) fn word_for(self, carried_floats: bool) -> &'static str {
        match self {
            Zone::Float(_) if carried_floats => tr!("Move here"),
            _ => self.word(),
        }
    }

    /// The name that a script (and the probe) knows the zone by.
    pub(super) fn slug(self) -> &'static str {
        match self {
            Zone::Beside(Side::Left) => "left",
            Zone::Beside(Side::Right) => "right",
            Zone::Beside(Side::Up) => "top",
            Zone::Beside(Side::Down) => "bottom",
            Zone::Swap => "swap",
            Zone::Float(Corner::TopLeft) => "float-top-left",
            Zone::Float(Corner::TopRight) => "float-top-right",
            Zone::Float(Corner::BottomLeft) => "float-bottom-left",
            Zone::Float(Corner::BottomRight) => "float-bottom-right",
        }
    }
}

/// How far in from the edge of the half that the box lies, in points: the half itself would touch the pane's own edge.
const SIDE_INSET: f32 = 6.0;
/// How much of its width and height the box of a swap leaves on each side: 18 per cent.
const SWAP_INSET: f32 = 0.18;
/// The forms of the box of a half and of a swap: a box of a half is a control and the box of a swap, which is nearly the pane, is a panel.
const HALF_FORM: Form = Form::Control;
const SWAP_FORM: Form = Form::Panel;
/// The word's own box: 24 points tall.
pub(super) const WORD_HEIGHT: f32 = 24.0;

/// The zone of a pane `w` by `h` that the point `(x, y)` is in, the point in the pane's own coordinates; none outside the pane. The four
/// corners come first and pop the carried pane out (`float_model::corner_zones`, in front of the bands), then the four bands that take a
/// drop (`layout::edge_zones`), and what is left in the middle is the swap.
#[cfg(test)]
pub(super) fn zone_in(w: f32, h: f32, x: f32, y: f32) -> Option<Zone> {
    zone_in_with(true, w, h, x, y)
}

/// The same where `corners` says whether a pane let go in a corner pops out (`Workspace::carried_may_float`): a pane that may not (a card of
/// the pile, or a tab that holds its three floats) finds the bands and the middle only, as every drop did before the corners.
pub(super) fn zone_in_with(corners: bool, w: f32, h: f32, x: f32, y: f32) -> Option<Zone> {
    if x < 0.0 || y < 0.0 || x > w || y > h {
        return None;
    }
    if corners {
        for (corner, zone) in float_model::corner_zones(w, h) {
            if x >= zone.x && x <= zone.right() && y >= zone.y && y <= zone.bottom() {
                return Some(Zone::Float(corner));
            }
        }
    }
    for (side, band) in edge_zones(w, h) {
        if x >= band.x && x <= band.right() && y >= band.y && y <= band.bottom() {
            return Some(Zone::Beside(side));
        }
    }
    Some(Zone::Swap)
}

/// The room that the panes of a layout take up between them, dividers and all: what the tree was laid out in.
pub(super) fn area_of(layout: &Layout) -> Option<Rect> {
    let mut rects = layout.panes.iter().map(|(_, rect)| *rect);
    let first = rects.next()?;
    let (left, top, right, bottom) = rects.fold((first.x, first.y, first.right(), first.bottom()), |(l, t, r, b), rect| {
        (l.min(rect.x), t.min(rect.y), r.max(rect.right()), b.max(rect.bottom()))
    });
    Some(Rect::new(left, top, right - left, bottom - top))
}

/// Where the pane `carried` would be if it were let go against the `side` of `target`, in the room `area`: the very arrangement that the drop
/// makes (`layout::rearrange` for a pane of this tab, `insert_leaf` for one that comes from another), laid out as the window lays it out.
/// None where the drop would not be made.
pub(super) fn landing(root: &Node, area: Rect, carried: PaneId, target: PaneId, side: Side) -> Option<Rect> {
    let tree = if root.contains(carried) {
        layout::rearrange(root, carried, target, side).ok()?
    } else if root.contains(target) {
        root.clone().insert_leaf(target, carried, side, 0.5)
    } else {
        return None;
    };
    tree.layout(area, pane_gap()).rect_of(carried)
}

/// The box for a drop against a side: the room that the carried pane would have afterwards, less `SIDE_INSET` all round, so that the box
/// lies inside the card that the pane will be and not on its edge.
pub(super) fn half_box(lands: Rect) -> (Rect, f32) {
    (
        Rect::new(lands.x + SIDE_INSET, lands.y + SIDE_INSET, (lands.w - 2.0 * SIDE_INSET).max(0.0), (lands.h - 2.0 * SIDE_INSET).max(0.0)),
        HALF_FORM.corner().points(),
    )
}

/// The box for a swap: the pane that would be swapped with, less 18 per cent on every side.
pub(super) fn swap_box(target: Rect) -> (Rect, f32) {
    (
        Rect::new(
            target.x + target.w * SWAP_INSET,
            target.y + target.h * SWAP_INSET,
            target.w * (1.0 - 2.0 * SWAP_INSET),
            target.h * (1.0 - 2.0 * SWAP_INSET),
        ),
        SWAP_FORM.corner().points(),
    )
}

/// What the carry of a pane looks like at this moment: which pane is lifted and since when, the zone the pointer is over and the box that
/// says it, with where the box was when the zone began, so that it glides.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Look {
    /// The pane that is carried and the time it was taken up; its body is dimmed from then.
    lifted: Option<(PaneId, Instant)>,
    /// The pane that was carried and the time it was put down (let go or cancelled); its body comes back to full over `LIFT_DIM`.
    put_down: Option<(PaneId, Instant)>,
    /// The pane and zone that the pointer is over now; none over no pane.
    pub(super) at: Option<(PaneId, Zone)>,
    /// Where the box is going and where it was when it set out (none when it came out of nothing), and when it set out.
    to: Option<(Rect, f32)>,
    from: Option<Rect>,
    since: Option<Instant>,
    /// Whether the box came from nothing (it fades in) or only moved.
    came_in: bool,
    /// How many times the zone has changed during this carry: a new number for each, so that a script and a test can tell.
    pub(super) changes: u32,
}

impl Look {
    /// A pane is taken up.
    pub(super) fn lift(&mut self, id: PaneId, now: Instant) {
        *self = Look { lifted: Some((id, now)), put_down: self.put_down.filter(|(was, _)| *was != id), ..Look::default() };
    }

    /// The carry ended, by a drop or by Escape: the box is gone and the body comes back to full. Whether anything changed.
    pub(super) fn put_down(&mut self, now: Instant) -> bool {
        let Some((id, _)) = self.lifted.take() else { return false };
        *self = Look { put_down: Some((id, now)), ..Look::default() };
        true
    }

    /// The pointer is over `at` now, and `shown` is the box that says it. Whether anything changed. `glides` is whether motion is wanted
    /// (`widgets::moves()`): where it is not the box is where it is going at once.
    pub(super) fn over(&mut self, at: Option<(PaneId, Zone)>, shown: Option<(Rect, f32)>, now: Instant, glides: bool) -> bool {
        if self.at == at {
            // The same zone: a pane that is resized under the pointer moves the box without a glide of its own.
            if self.to == shown {
                return false;
            }
            self.to = shown;
            return true;
        }
        let was = self.drawn(now, glides);
        self.came_in = was.is_none() && shown.is_some();
        self.from = if glides { was.map(|(rect, _)| rect) } else { None };
        self.to = shown;
        self.at = at;
        self.since = Some(now);
        self.changes += 1;
        true
    }

    /// How long the box has been on its way, if it is on one.
    fn gone(&self, now: Instant) -> Option<Duration> {
        self.since.map(|since| now.saturating_duration_since(since))
    }

    /// The box as it is drawn at `now`: gliding from where it was to where its zone is, and the radius of its corners.
    pub(super) fn drawn(&self, now: Instant, glides: bool) -> Option<(Rect, f32)> {
        let (to, radius) = self.to?;
        let (Some(from), Some(gone)) = (self.from, self.gone(now)) else { return Some((to, radius)) };
        if !glides {
            return Some((to, radius));
        }
        Some((glide::lerp_rect(from, to, glide::along(DROP_BOX, gone)), radius))
    }

    /// How clear the box is at `now`: it comes out of nothing over `DROP_IN` and is whole once it is moving between zones.
    pub(super) fn clear(&self, now: Instant, glides: bool) -> f32 {
        match (self.came_in && glides, self.gone(now)) {
            (true, Some(gone)) => glide::along(DROP_IN, gone),
            _ => 1.0,
        }
    }

    /// How clear the body of pane `id` is at `now`: half while it is carried (it dims over `LIFT_DIM`) and back to full over the same time
    /// once it is put down. A pane that is not the one gives 1.
    pub(super) fn body_of(&self, id: PaneId, now: Instant, glides: bool) -> f32 {
        let at = |from: f32, to: f32, since: Instant| {
            if glides { glide::lerp(from, to, glide::along(LIFT_DIM, now.saturating_duration_since(since))) } else { to }
        };
        match (self.lifted, self.put_down) {
            (Some((lifted, since)), _) if lifted == id => at(1.0, LIFT_OPACITY, since),
            (_, Some((put, since))) if put == id => at(LIFT_OPACITY, 1.0, since),
            _ => 1.0,
        }
    }

    /// Whether something is still on its way at `now`, which asks for another frame.
    pub(super) fn moving(&self, now: Instant) -> bool {
        let busy = |since: Instant, time: Duration| now.saturating_duration_since(since) < time;
        self.lifted.is_some_and(|(_, since)| busy(since, LIFT_DIM.time))
            || self.put_down.is_some_and(|(_, since)| busy(since, LIFT_DIM.time))
            || self.since.is_some_and(|since| self.to.is_some() && busy(since, DROP_BOX.time.max(DROP_IN.time)))
    }
}

impl Workspace {
    /// A pane is taken up (its head began to be dragged): from now on it is dimmed and its bands take a drop.
    pub(super) fn lift_pane(&mut self, id: PaneId) {
        self.carrying = Some(id);
        self.drop_look.lift(id, widgets::now());
    }

    /// The carry is over, however it ended: nothing is carried, no box is shown, and the pane comes back to full.
    pub(super) fn put_down_pane(&mut self) -> bool {
        let was = self.carrying.take().is_some();
        let looked = self.drop_look.put_down(widgets::now());
        self.park.pocket = None;
        // A row of an earlier session that was carried over the panes (`session_drop`) is put down with the rest.
        let row = std::mem::take(&mut self.files.card.carrying_session);
        self.files.card.session_over = None;
        was || looked || row
    }

    /// The pointer is at `position` (the window's own points) with a pane carried: which zone of which pane it is over now, which the box
    /// then moves to. A pane is never a zone of itself.
    pub(super) fn carry_over(&mut self, position: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut Context<Self>) {
        let Some(carried) = self.carrying else { return };
        let (x, y) = (crate::scale::design(f32::from(position.x)), crate::scale::design(f32::from(position.y)));
        // Over the slot along the foot the pane lands on no pane (so no box is shown) and the slot lights: a drop there parks it. A pane that is parked
        // already (its chip is carried) has no slot.
        let now = widgets::now();
        let in_pocket = self.carries_to_park() && area_of(&self.layout).is_some_and(|area| super::park::foot::over_slot(area, x, y));
        let pocket_moved = self.park.over_pocket(in_pocket, now);
        let corners = self.carried_may_float();
        let over = self
            .layout
            .panes
            .iter()
            .find(|(id, rect)| !in_pocket && *id != carried && x >= rect.x && x <= rect.right() && y >= rect.y && y <= rect.bottom())
            .and_then(|(id, rect)| zone_in_with(corners, rect.w, rect.h, x - rect.x, y - rect.y).map(|zone| (*id, zone, *rect)));
        let at = over.map(|(id, zone, _)| (id, zone));
        let area = area_of(&self.layout);
        let shown = over.and_then(|(target, zone, rect)| match zone {
            Zone::Beside(side) => {
                let root = &self.tabs.get(self.active)?.root;
                landing(root, area?, carried, target, side).map(half_box)
            }
            Zone::Swap => Some(swap_box(rect)),
            Zone::Float(corner) => {
                // The box is the float where it would stand: the corner of the TAB nearest to the corner of this pane, at the size the carried
                // pane has when it is a float already, and at the size of its tile when it is tiled (what the pop-out makes of it).
                let area = area?;
                let tab = self.tabs.get(self.active)?;
                let size = match self.float.get(tab.id, carried) {
                    Some(float) => float.size,
                    None => self.float_size_of_tile(carried),
                };
                Some((float_model::float_rect(area, float_model::tab_corner_for(area, rect, corner), size), Form::Panel.corner().points()))
            }
        });
        let moved = self.drop_look.over(at, shown, now, widgets::moves());
        if moved || pocket_moved {
            cx.notify();
        }
    }

    /// The box over the panes that says where the carried pane would land, and nothing when none is carried or the pointer is over no pane.
    /// It asks for frames while it glides, fades in or while a body dims.
    pub(super) fn drop_preview(&self, window: &mut Window) -> Option<gpui_kit::AnyElement> {
        let now = widgets::now();
        let glides = widgets::moves();
        if glides && self.drop_look.moving(now) && !widgets::step_mode() {
            window.request_animation_frame();
        }
        self.carrying?;
        let (_, zone) = self.drop_look.at?;
        let (rect, _) = self.drop_look.drawn(now, glides)?;
        let theme = self.theme;
        let clear = self.drop_look.clear(now, glides);
        let carried_floats = self.carried_is_float();
        let word = div()
            .flex_none()
            .h(px(WORD_HEIGHT))
            .px(px(10.0))
            .flex()
            .items_center()
            .shaped(Form::Chip)
            .bg(design::drop_fill(&theme))
            .text_color(theme.on_fill)
            .text_size(px(12.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .child(zone.word_for(carried_floats));
        let slug = zone.slug();
        // The box of a float is the float where it would stand: a ring that says its edge and no wash (Tern's `.tn-drop.float`), so that the
        // pane under it is read through it.
        let floats = matches!(zone, Zone::Float(_));
        Some(
            probe::named(
                div()
                    .id("drop-box")
                    .absolute()
                    .left(px(rect.x))
                    .top(px(rect.y))
                    .w(px(rect.w))
                    .h(px(rect.h))
                    .flex()
                    .items_center()
                    .justify_center()
                    // The corner is the ladder's rung that `half_box` or `swap_box` gave the box (`radius`), written where the corner lint reads it.
                    .shaped(if matches!(zone, Zone::Swap | Zone::Float(_)) { Form::Panel } else { Form::Control })
                    .when(!floats, |box_| box_.bg(design::drop_wash(&theme, design::DROP_BOX_WASH)))
                    .shadow(vec![design::drop_ring(&theme, if floats { 1.5 } else { 1.0 })])
                    .opacity(clear)
                    .child(word),
                move || format!("drop-box-{slug}"),
            )
            .into_any_element(),
        )
    }
}
