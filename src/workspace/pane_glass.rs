//! The glass under each pane (the file's `pane_glass`, off unless it says on; tried on the panes first). In the Glass look the window stands on ONE glass and every card is a translucent fill laid
//! over it. With the switch on, each pane's card also stands on a layer of glass of its own, the size and the corners of the card, so that the card is a surface over the desktop of its own and not
//! only a fill over the one sheet under all of them: the shape that a window has where every pane and every sheet has its own tinted layer.
//!
//! The layer is a view of the system under everything GPUI paints (`macos::place_pane_glass`: GPUI paints on a clear layer, and a view under it shows through wherever a card leaves pixels
//! see-through), so it exists only where there is one to make: a Mac whose system has the liquid glass, in the app, in the Glass look. This file decides which panes have a layer in a frame and how
//! clear it is (`plan`, the part a test reads), and hands the plan to the system.
//!
//! A layer stands under a card that stands still. A card that a zoom or a split carries in a box has none while it is carried, and neither has any card while the panes slide beside a list that came
//! or went, while the list's drawer or the strip at the foot comes over the panes (their layer is cut where those are, and a view under the whole window would show through the cut), or while the Board
//! is over them: the system's view is moved from here, between two frames, and cannot follow a card that GPUI moves inside a frame; it comes back under the card when the card has stopped. A card that
//! the fade of the panes that are not in front has cleared (an inactive pane, when the settings fade them) has the layer as clear as the card.

use super::*;
use crate::theme::Theme;

/// A pane's card as a frame draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Card {
    pub(super) pane: PaneId,
    /// Where the card is, in design points (what the layout says).
    pub(super) rect: Rect,
    /// How far the card's fill is cleared by the settings' fade of the panes that are not in front, from none (0) to all (1).
    pub(super) cleared: f32,
    /// Whether the card stands where the layout puts it, and not in a box that a zoom or a split is carrying.
    pub(super) still: bool,
}

/// A layer of glass under a card: for which pane, where, and how clear (1 is all there).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layer {
    pub(super) pane: PaneId,
    pub(super) rect: Rect,
    pub(super) alpha: f32,
}

/// Which panes have a layer of glass in this frame. None unless the switch is on and the window is in the Glass; none while the panes are not calm (`calm` is false: they are on a slide, or
/// something that cuts their layer is over them), since every card is somewhere between two places or partly covered then; and one for each card that stands still and is not cleared whole.
pub(super) fn plan(on: bool, glass: bool, calm: bool, cards: &[Card]) -> Vec<Layer> {
    if !on || !glass || !calm {
        return Vec::new();
    }
    cards
        .iter()
        .filter(|card| card.still && card.cleared < 1.0)
        .map(|card| Layer { pane: card.pane, rect: card.rect, alpha: (1.0 - card.cleared).clamp(0.0, 1.0) })
        .collect()
}

/// Whether this system can draw a layer of glass under a pane: a Mac that has the system's liquid glass (macOS 26 on). The Settings row says so where it cannot, and the window asks the system for nothing.
pub(crate) fn supported() -> bool {
    #[cfg(target_os = "macos")]
    {
        crate::macos::liquid_glass()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// How much of the window's tint a pane's layer takes: the card's own fill is over it as well, so half.
#[cfg(target_os = "macos")]
const TINT_SHARE: f32 = 0.5;

impl Workspace {
    /// Whether the strip of the tabs that hides is over the panes at the window's foot now, up or on its way: its strip of the panes' layer is cut away (`layer_above_strip`).
    fn strip_is_over_the_panes(&self) -> bool {
        self.strip_hides() && self.strip_below() && self.strip_out() > 0.0
    }

    /// Gives the system the layers of this frame. `render_panes` says which panes stand still (the ones that a zoom or a split does not carry in a box).
    pub(super) fn place_pane_glass(&self, panes: &[(PaneId, Rect)], carried: &[PaneId], window: &Window) {
        let board = self.overview.is_some();
        let now = widgets::now();
        let cards: Vec<Card> = panes
            .iter()
            .map(|(pane, rect)| Card {
                pane: *pane,
                rect: *rect,
                cleared: if board { 1.0 } else { self.fades.of(*pane, now).surface },
                still: !carried.contains(pane),
            })
            .collect();
        let calm = !self.panes_are_sliding() && !self.drawer_is_drawn() && !self.strip_is_over_the_panes();
        let layers = plan(self.config.pane_glass, self.theme.glass, calm, &cards);
        #[cfg(test)]
        tests::note(&layers);
        hand_over(window, &layers, &self.theme);
    }
}

/// What the system is asked: the layers in real points (design points at the interface scale), the window's tint taken `TINT_SHARE` of. Nothing where the system cannot draw them or where a picture is
/// being made, which has no desktop to let through (`theme::glass_blurs`).
#[cfg(target_os = "macos")]
fn hand_over(window: &Window, layers: &[Layer], theme: &Theme) {
    if !crate::theme::glass_blurs() || !supported() {
        return;
    }
    let factor = f64::from(crate::scale::factor());
    let layers: Vec<crate::macos::PaneGlass> = layers
        .iter()
        .map(|layer| crate::macos::PaneGlass {
            pane: layer.pane,
            shape: crate::panel::Shape {
                x: f64::from(layer.rect.x) * factor,
                y: f64::from(layer.rect.y) * factor,
                w: f64::from(layer.rect.w) * factor,
                h: f64::from(layer.rect.h) * factor,
                radius: f64::from(crate::design::Form::Card.corner().points()) * factor,
            },
            alpha: layer.alpha,
        })
        .collect();
    let [red, green, blue, alpha] = theme.tint;
    crate::macos::place_pane_glass(window, &layers, [red, green, blue, alpha * TINT_SHARE]);
}

#[cfg(not(target_os = "macos"))]
fn hand_over(_: &Window, _: &[Layer], _: &Theme) {}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        /// What the last frame of a window of this thread asked of the system, for the window tests.
        static LAST: RefCell<Vec<Layer>> = const { RefCell::new(Vec::new()) };
    }

    pub(in super::super) fn note(layers: &[Layer]) {
        LAST.with(|last| *last.borrow_mut() = layers.to_vec());
    }

    pub(in super::super) fn last() -> Vec<Layer> {
        LAST.with(|last| last.borrow().clone())
    }
}
