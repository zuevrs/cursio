//! The three dots at the end of the row of an agent at work that stands alone in the Sessions panel (b3706): they open the menu that the right button opens
//! on the row. A window of GPUI's test platform with stand-in panes, clicked through the real input path.

use super::*;
use crate::workspace::popover_kit::{drawn};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// Where the menu is asked to open.
pub(super) fn at() -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(120.0), gpui_kit::px(160.0))
}

/// The menu of the pane that the right button opens on its row, and the names of its lines.
pub(super) fn head_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_head_menu(pane, at(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle, "pane-menu-")
}

pub(super) fn put_the_menu_away(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_pane_menu(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

// DELETED (his A1089a, rule 8): the tests of rows of the Running group of the old panel at the left (and of the walks and fields that read them): no row of the group is drawn any more, a Thread at work is a row of the list's tabs.