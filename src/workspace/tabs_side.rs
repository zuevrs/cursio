//! Which side of the window the list of the vertical tabs stands on (`tabs_side`, build187, b673): the window's side of the key. The side that is read from
//! the config, the width that each side keeps (`SidebarState::chosen`), the one place where the cards beside the list are worked out (`room`: the panes, the
//! Sessions panel and the Files and Changes panel for a list at either edge) and what a change of the side lets go of.
//!
//! The list is drawn by the one `side_column`, which stands at its edge by `TabsSide`, and the rules that were written for a list at the left (the drawer's
//! pointer, the swipe, the drag of the list's own edge) are fed a mirrored x (`sidebar::from_edge`), so a list at the right is the same rules seen in a
//! mirror and none of them is written twice. A list at the left lays out as it always did, to the point.
//!
//! Each edge of the window has ONE sidebar (build314, his A914e: two sidebars at the right "did not look good"): with the list at the right the Files and Changes panel
//! stands at the LEFT of the panes, where the Sessions panel stands, and the list is alone at the right (`FilesAt`, `Workspace::files_edge`).

use super::one_surface::Margins;
use super::*;
use crate::layout::Rect;
use crate::sidebar::{self as model, Edges};

/// The edge of the panes that the Files and Changes panel stands at. It is the panel's own place and not the panel's identity (`files_panel::Side` is that: the Sessions panel is
/// `Side::Left` and the Files and Changes panel is `Side::Right`, which is what their widths, their memory and their names are keyed by, whichever edge they stand at).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum FilesAt {
    /// Beside the panes' right edge: where the panel has always stood, and where it stands with the list at the left.
    #[default]
    Right,
    /// Beside the panes' left edge, inside the Sessions panel where that one is drawn: the list stands at the right, so the panel goes to the other edge.
    Left,
}

impl FilesAt {
    /// Whether the panel stands at the panes' left edge.
    pub(super) fn left(self) -> bool {
        self == FilesAt::Left
    }
}

/// Where the cards stand under the bar (or at the window's top edge in a window in one row): the panes' room and the two panels beside them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Room {
    /// What the panes of a tab are laid out in.
    pub(super) panes: Rect,
    /// The Sessions panel, which stands at the left of the panes (beside the list when the list is at the left): none when it is not drawn.
    pub(super) sessions: Option<Rect>,
    /// The Files and Changes panel: at the right of the panes, at the window's right edge, where the list stands at the left; with the list at the right, at the left of the panes
    /// (`FilesAt`), after the Sessions panel where that one is drawn: none when it is not drawn.
    pub(super) files: Option<Rect>,
}

/// How much of the panes' width a panel takes beside them, with the gap after it: nothing where it is not drawn.
fn beside(dock: f32, margins: Margins) -> f32 {
    if dock > 0.0 { dock + margins.between } else { 0.0 }
}

/// Where the first card that is not the Sessions panel begins at the window's left: after the list where that stands at the left, the ground, and the Sessions panel with its gap where
/// that is drawn. The Files and Changes panel begins there when it stands at the left of the panes (`FilesAt::Left`), and the pointer measures its width from there (`files_width_at`).
pub(super) fn first_left(edges: Edges, margins: Margins, sessions: f32) -> f32 {
    edges.left + margins.left + beside(sessions, margins)
}

/// The cards for a window `window` (width, height) with the list at `edges`, the cards beginning `top` down, and the panels drawn at the widths `docks`
/// (sessions, files; 0 for one that is not drawn: `Workspace::docks` of the window), the Files and Changes panel at the edge `files_at` says. The panes keep the ground that `margins` says at the
/// window's edge, beside the list and at the foot, and what it says beside a panel: the one gutter of 8 at the foot, between the cards and at each side where no list stands, and none beside
/// a list, in a window of a Mac and in one of Windows, in either style (`one_surface.rs`). This is the one place where the room is worked out: the bar,
/// the focus ring and the drag of a panel's edge ask it, and none of them carries a copy of the sums.
pub(super) fn room(window: (f32, f32), edges: Edges, top: f32, docks: (f32, f32), margins: Margins, files_at: FilesAt) -> Room {
    let (width, height) = window;
    let (sessions, files) = docks;
    let (files_before, files_after) = match files_at {
        FilesAt::Left => (beside(files, margins), 0.0),
        FilesAt::Right => (0.0, beside(files, margins)),
    };
    let beside_left = beside(sessions, margins) + files_before;
    let beside_right = files_after;
    let tall = (height - top - margins.bottom).max(0.0);
    Room {
        panes: Rect::new(
            edges.left + margins.left + beside_left,
            top,
            (width - edges.list() - margins.across() - beside_left - beside_right).max(0.0),
            tall,
        ),
        sessions: (sessions > 0.0).then(|| Rect::new(edges.left + margins.left, top, sessions, tall)),
        files: (files > 0.0).then(|| match files_at {
            FilesAt::Right => Rect::new(width - edges.right - margins.right - files, top, files, tall),
            FilesAt::Left => Rect::new(first_left(edges, margins, sessions), top, files, tall),
        }),
    }
}

/// How wide a pointer at `pointer` (in design points) makes the Files and Changes panel by its edge: from the panes' right edge to the pointer where the panel stands at the right
/// (the pointer is the panel's left side), and from where the panel begins to the pointer where it stands at the left (the pointer is its right side). The window is `window_width` wide.
pub(super) fn files_width_at(files_at: FilesAt, pointer: f32, window_width: f32, edges: Edges, margins: Margins, sessions: f32) -> f32 {
    match files_at {
        FilesAt::Right => window_width - edges.right - margins.right - pointer,
        FilesAt::Left => pointer - first_left(edges, margins, sessions),
    }
}

/// Where the panel's box is drawn while it crosses to the other edge of the panes, `done` of the way: the whole way back at the start and its own place at the end, on the list's one curve
/// (`widgets::list_way`) as the panes' own slide is (`sidebar::sway_offset`). `from` is where its left side stood before, `to` where it stands now.
pub(super) fn crossing_x(from: f32, to: f32, done: f32) -> f32 {
    to + (from - to) * (1.0 - widgets::list_way(done))
}

/// Where the strip that is taken to resize a panel stands: across the gap between the panel and the panes, its middle on the side of the panel that faces them (the right side of a panel at the
/// left of the panes, the left side of one at their right). The strip is 10 points wide.
pub(super) fn dock_edge_x(rect: Rect, panes_at_right: bool) -> f32 {
    if panes_at_right { rect.x + rect.w - 5.0 } else { rect.x - 5.0 }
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

    /// Whether the cards are LAID as Rex Beta lays them (`one_surface.rs`; `design33` gave the Glass these numbers and `design34` gave them to Classic, his words of 2026-11-11: "первая
    /// картинка это гласс, тут все ок с раундами. вторая картинка классик, видно проблемы что были в глассе с раундами"): one gutter of 8 round every card, a corner of 10 at each of its
    /// four corners, the list's column as the ground, and no row of the window over the cards where the list stands at the left. It is GEOMETRY, and every window has it, a Mac's and a
    /// Windows' alike, in either interface style: what the style changes is the material of the cards (`glass_cards`). A window of Windows kept its cards on a ground of 12 with the
    /// head of a pane in the bar's row until build324 (his A937a, 2026-11-16, «и на виндоус наверное тоже», after his words that the glass of Rex is the look he wants); now it lays them as a
    /// Mac's are laid, and the three buttons of its caption (`caption.rs`) stand over the top right corner, which the bar's buttons and the head of the card at the window's right edge keep clear
    /// of (`head_row.rs`). Where the geometry is asked for (the margins, where the cards begin, whether the bar's buttons stand over the heads) it asks this and never the style. This one
    /// line is the way back to the old layout of Windows: `!crate::caption::windows_window()` (`Margins::GROUND` and the heads in the bar's row, `head_row::HeadRow::row`, are still there for it).
    pub(super) fn rex_geometry(&self) -> bool {
        true
    }

    /// Whether the cards are the MATERIAL of the Glass of a Mac: a fill that is see-through and a card that has no outline in a Light look and no lift (Rex Beta's). This is the style's:
    /// a card of Classic is solid, keeps its lift and its hairline, and lies at the same places (`rex_geometry`). The Glass of Windows is it too since build324: its cards lie on the window's
    /// ground over the acrylic and are made as a Mac's are (`Theme::card_on_ground`).
    pub(super) fn glass_cards(&self) -> bool {
        self.theme.glass && self.rex_geometry()
    }

    /// How much ground the cards leave at the window's sides and foot and beside a panel, in a window this wide (`Margins::of`): the one place that says it.
    pub(super) fn margins(&self, window_width: f32) -> Margins {
        Margins::of(self.rex_geometry(), self.list_edges(window_width))
    }

    /// Where the cards stand in a window of this size, the panels at the widths they are drawn at: what `render` lays out, asked for by what must know it between frames.
    pub(super) fn card_room(&self, window: (f32, f32)) -> Room {
        let width = window.0;
        room((width, self.cards_height(window.1)), self.list_edges(width), self.cards_top(width), self.docks(width), self.margins(width), self.files_edge(width))
    }

    /// The edge of the panes that the Files and Changes panel stands at in a window this wide (build314, his A914e: one sidebar for each edge of the window): the one the list does NOT
    /// stand at. With the list at the left the panel is at the right, as it always was; with the list at the right it is at the LEFT, where the Sessions panel stands. It follows the
    /// SETTING and not what is drawn at the moment, so that it does not jump to the other edge each time the list's drawer comes or goes: a list that hides itself, or that is put
    /// away in a window of Windows, still leaves the panel at the left. Two windows keep it at the right: one that has no room for the list (under `WINDOW_LEAST` the strip has the tabs
    /// and there is no list at any edge), and a window of a Mac in one row (`one_row`: the list is put away, nothing is at the right edge, and the first card at the left wears the
    /// window's buttons, which only the Sessions panel is made to do).
    pub(super) fn files_edge(&self, window_width: f32) -> FilesAt {
        if self.list_at_right() && self.list_room(window_width) > 0.0 && !self.one_row(window_width) { FilesAt::Left } else { FilesAt::Right }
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
