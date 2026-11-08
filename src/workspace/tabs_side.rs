//! Which side of the window the list of the vertical tabs stands on (`tabs_side`, build187, b673): the window's side of the key. The side that is read from
//! the config, the width that each side keeps (`SidebarState::chosen`), the one place where the cards beside the list are worked out (`room`: the panes, the
//! Sessions panel and the Files and Changes panel for a list at either edge) and what a change of the side lets go of.
//!
//! The list is drawn by the one `side_column`, which stands at its edge by `TabsSide`, and the rules that were written for a list at the left (the drawer's
//! pointer, the swipe, the drag of the list's own edge) are fed a mirrored x (`sidebar::from_edge`), so a list at the right is the same rules seen in a
//! mirror and none of them is written twice. A list at the left lays out as it always did, to the point.

use super::*;
use crate::layout::Rect;
use crate::sidebar::{self as model, Edges};

/// Where the cards stand under the bar (or at the window's top edge in a window in one row): the panes' room and the two panels beside them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Room {
    /// What the panes of a tab are laid out in.
    pub(super) panes: Rect,
    /// The Sessions panel, which stands at the left of the panes (beside the list when the list is at the left): none when it is not drawn.
    pub(super) sessions: Option<Rect>,
    /// The Files and Changes panel, which stands at the right of the panes (beside the list when the list is at the right: from the window's edge, the
    /// list, then the panel): none when it is not drawn.
    pub(super) files: Option<Rect>,
}

/// The cards for a window `window` (width, height) with the list at `edges`, the cards beginning `top` down, and the panels drawn at the widths `docks`
/// (sessions, files; 0 for one that is not drawn: `Workspace::docks` of the window less the list). The panes keep the margin `INSET` at the window's edge
/// and beside the list, and the `GAP` beside a panel. A list at the left lays out as the window did before the list had a side.
pub(super) fn room(window: (f32, f32), edges: Edges, top: f32, docks: (f32, f32)) -> Room {
    let (width, height) = window;
    let (sessions, files) = docks;
    let beside_left = if sessions > 0.0 { sessions + GAP } else { 0.0 };
    let beside_right = if files > 0.0 { files + GAP } else { 0.0 };
    let tall = (height - top - INSET).max(0.0);
    Room {
        panes: Rect::new(edges.left + INSET + beside_left, top, (width - edges.list() - 2.0 * INSET - beside_left - beside_right).max(0.0), tall),
        sessions: (sessions > 0.0).then(|| Rect::new(edges.left + INSET, top, sessions, tall)),
        files: (files > 0.0).then(|| Rect::new(width - edges.right - INSET - files, top, files, tall)),
    }
}

impl Workspace {
    /// The side of the window the list of the vertical tabs stands on. With the tabs along the top there is no list and the side means nothing.
    pub(super) fn tabs_side(&self) -> TabsSide {
        self.config.tabs_side
    }

    /// The width the list's edge was taken to on the side it stands on now: none where it never was (each side keeps its own).
    pub(super) fn list_chosen(&self) -> Option<f32> {
        self.sidebar.chosen(self.tabs_side())
    }

    /// How wide the list would be in a window this wide if it were shown: nothing in a window under `WINDOW_LEAST`, else what was chosen on its side.
    pub(super) fn list_room(&self, window_width: f32) -> f32 {
        model::width(window_width, true, self.list_chosen())
    }

    /// How much of the window the list takes at each edge now: nothing where it is put away, hides in a drawer or the tabs are along the top.
    pub(super) fn list_edges(&self, window_width: f32) -> Edges {
        model::edges(self.side_width(window_width), self.tabs_side())
    }

    /// Whether the list stands at the right edge, shown or in its drawer (the bar keeps the lights and Sessions at the left then, and the head of the
    /// list is mirrored). With the tabs along the top there is no list to stand anywhere.
    pub(super) fn list_at_right(&self) -> bool {
        self.vertical() && self.tabs_side() == TabsSide::Right
    }

    /// The key `tabs_side` was changed: what the old side had is let go (`SidebarState::side_changed`) and the new side is drawn from the next frame.
    pub(super) fn tabs_side_changed(&mut self, _now: TabsSide, cx: &mut Context<Self>) {
        self.sidebar.side_changed();
        cx.notify();
    }
}
