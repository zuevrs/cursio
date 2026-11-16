//! The menu of a pane in a window that is lower than the menu is (`open_menu_lines`): it is as tall as the window lets it be, ends inside the window, and scrolls inside that, as the other
//! long menus of the window do (the schemes of Customize, the tabs of the sidebar). A menu that was only as wide as it was asked to be stood as tall as its lines, and its last
//! lines (the pane's own `Close` among them) were under the foot of a small window, where nothing could take the pointer to them.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The window is `height` points high and the menu of the pane at its head is opened where a press on it was: the box that the window drew for the menu, as its left and top edge, its
/// width and its height.
fn open(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, height: f32) -> [f32; 4] {
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(60.0));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1_000.0), gpui_kit::px(height)));
        window.bounds_changed(cx);
        workspace.update(cx, |ws, cx| {
            ws.close_pane_menu(window, cx);
            ws.open_head_menu(81, at, window, cx);
        });
    })
    .expect("the window is open");
    cx.run_until_parked();
    let drawn = spots(cx, handle, "pane-menu");
    drawn.get("pane-menu").copied().unwrap_or_else(|| panic!("the menu of the pane is drawn in a window {height} high; what is: {:?}", drawn.keys().collect::<Vec<_>>()))
}

#[gpui_kit::test]
fn the_menu_of_a_pane_ends_inside_a_window_that_is_lower_than_it_is_and_inside_one_that_is_640_high(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[81, 82], "main", window, cx);
        ws
    });
    // As tall as it is where the window has room for all of it.
    let natural = open(cx, handle, &workspace, 1_400.0);
    assert!(natural[3] > 200.0 && natural[1] + natural[3] <= 1_400.0, "the menu has its lines and is whole in a tall window: {natural:?}");

    // In a window 640 high, in one that is lower than the menu by a few lines, and in a small one: the menu ends inside the window.
    let mut outside = Vec::new();
    for height in [640.0, (natural[3] - 60.0).max(300.0), 480.0] {
        let card = open(cx, handle, &workspace, height);
        if card[1] + card[3] > height + 0.5 {
            outside.push((height, card));
        }
    }
    assert!(outside.is_empty(), "the menu is {} high when nothing stops it; it ends under the foot of the window in these ((window height, its box)): {outside:?}", natural[3]);
}
