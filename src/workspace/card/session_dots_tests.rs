//! The three dots at the end of the row of an agent at work that stands alone in the Sessions panel (b3706): they open the menu that the right button opens
//! on the row. A window of GPUI's test platform with stand-in panes, clicked through the real input path.

use super::session_flat_tests::panel_at_work;
use super::*;
use crate::workspace::popover_kit::{click, drawn};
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

#[gpui_kit::test]
fn a_row_at_work_that_stands_alone_has_the_three_dots_and_they_open_the_menu_that_the_right_button_opens(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_at_work(cx, &[("Review the plan", "Claude")], Vec::new());
    let dots = drawn(cx, handle, "session-family-menu-");
    assert_eq!(dots, ["session-family-menu-0"], "the row has its dots: what else the slot of the row has is the pencil that names its tab");
    let by_the_right_button = head_menu(cx, handle, &view, 1);
    assert!(by_the_right_button.iter().any(|name| name == "pane-menu-split-right") && by_the_right_button.iter().any(|name| name == "pane-menu-close"), "{by_the_right_button:?}");
    put_the_menu_away(cx, handle, &view);
    assert!(drawn(cx, handle, "pane-menu-").is_empty(), "the menu is put away");
    click(cx, handle, "session-", "session-family-menu-0");
    let by_the_dots = drawn(cx, handle, "pane-menu-");
    assert_eq!(by_the_dots, by_the_right_button, "the dots open the same menu");
}
