//! The layers that the window draws over its content: the ONE table of their order, and the ONE function that says where a card that hangs under a row of a pane stands (`hang_under`).
//!
//! What lies over something of the window has a place in this order, bottom to top, and nothing else decides it:
//!
//! 1. The panes, in the window's tree: their heads, their bodies, and what hangs in a body (the cards that a head opens, the Find bar, the selection's pill), and the floats that stand
//!    over them. Where the Browser's own pages are the system's views they lie over all of this, so the floats go to 2 as soon as the window has such pages (`Workspace::native_layered`).
//! 2. The window's own layer, in the order of its tree (`Layer::Window`): the floats of a window that has the Browser's pages, the menus that are not deferred, the form of a task, the column
//!    of notices, the cards docked over a Thread's field.
//! 3. The layers that are deferred by `Layer::level`: the card of a row, a sheet, a menu, the kit's popups.
//! 4. The tips (and the cards of a head's tiles, which are tips that the pointer may go into): GPUI paints its tooltip layer after every deferred layer and shows one at a
//!    time, the last one asked for, so a tip is always on top and two of them never stand together.
//!
//! A card, a sheet and a menu close on Esc and on a press outside them; a tip closes on a press and on a scroll, which is GPUI's. A card that hangs from a head opens under the head and never over it.
//! Cursor's order is the model (its toasts under its menus, its dialogs under its tips); ours differs in one place, kept on purpose: the notices stand over the menus of the tree,
//! so that the Undo of a notice stays in reach while a menu is open.

use crate::layout::Rect;

/// The deferred layers of the window, bottom to top. A layer that is drawn deferred (`gpui_kit::deferred(..).with_priority(..)`) takes its priority from `level`, and no priority is
/// written as a number anywhere else: a test reads the source and fails on one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Layer {
    /// The window's own layer (the default of a deferred layer: the menus of the tree, the form of a task, the notices) and the cards that a Thread docks over its field (`foot_card`:
    /// what runs, what is asked). They keep the order they have in the tree.
    Window,
    /// What hangs for a moment over a place of the window: the card of a row of the list when the pointer rests on it, and the list of offers over a Thread's field. Over the cards of
    /// the foot: a card in the tree's own order was painted before every deferred layer, so the process card of a Thread's field stood over its last line.
    Card,
    /// A sheet over the whole window: the settings, the first-run screen, the import, the Looks editor. Over the window's own layer, which a sheet that is only a child of the shell
    /// would be under, and under the menus.
    Sheet,
    /// The menus of the window, its palette, and the pickers of the settings: over every sheet and card, under what the kit lays for itself. A menu in the tree's own order was
    /// painted before every deferred layer, so the card of what a Thread had left running stood over the middle of the pane's menu and took the presses that were meant for its lines.
    Menu,
    /// The kit's own popups (`gpui_kit::base::POPUP_PRIORITY`).
    Popup,
    /// The submenus of a menu and the cards that hang from a popup: one over the popup they hang from.
    PopupOver,
}

impl Layer {
    /// Every layer, bottom to top.
    #[cfg(test)]
    pub(crate) const ALL: [Layer; 6] = [Layer::Window, Layer::Card, Layer::Sheet, Layer::Menu, Layer::Popup, Layer::PopupOver];

    /// The priority that GPUI sorts the deferred layers by: the higher is painted later, over the lower; layers of one level keep the order they have in the tree.
    pub(crate) const fn level(self) -> usize {
        match self {
            Layer::Window => 0,
            Layer::Card => 1,
            Layer::Sheet => 2,
            Layer::Menu => 3,
            Layer::Popup => gpui_kit::base::POPUP_PRIORITY,
            Layer::PopupOver => gpui_kit::base::POPUP_PRIORITY + 1,
        }
    }
}

/// Where a card that hangs under a row of a pane stands in the pane's body: at the right of `room`, `gap` under `holder` (the row that the card belongs to, with the fade of its fill under it, which
/// the card never lies over), and as tall as what is left of `room` under it, so that a card of rows scrolls in it and no row falls out of the pane. A card wider than `room` is cut to its width.
/// Pure: the same asks give the same place in every frame, so a card does not jump while it is open.
pub(crate) fn hang_under(holder: Rect, room: Rect, width: f32, gap: f32) -> Rect {
    let wide = width.max(0.0).min(room.w.max(0.0));
    let top = (holder.bottom() + gap).max(room.y).min(room.bottom().max(room.y));
    Rect::new(room.right() - wide, top, wide, (room.bottom() - top).max(0.0))
}
