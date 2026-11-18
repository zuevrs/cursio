//! The list of tabs that `Move to…` opens in the place of a pane's menu (`open_move_list`) in a window that is lower than the list is: it is as tall as the window lets it be, ends inside
//! the window, and scrolls inside that, as the menu of the pane does (`pane_menu_low_window_tests`). The list names up to twelve tabs under its caption; it stood as tall as its lines, and its
//! last tabs were under the foot of a low window, where nothing could take the pointer to them.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The window is `height` points high and the list of `Move to…` is opened for the pane `81`, where a press on the head of the pane was: the box that the window drew for it, as its left and
/// top edge, its width and its height.
fn open(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, height: f32) -> [f32; 4] {
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(60.0));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1_000.0), gpui_kit::px(height)));
        window.bounds_changed(cx);
        workspace.update(cx, |ws, cx| {
            ws.close_pane_menu(window, cx);
            ws.open_head_menu(81, at, window, cx);
            ws.line_do(menus::LineDo::Tabs, 81, at, window, cx);
        });
    })
    .expect("the window is open");
    cx.run_until_parked();
    let drawn = spots(cx, handle, "pane-menu");
    drawn.get("pane-menu").copied().unwrap_or_else(|| panic!("the list of tabs is drawn in a window {height} high; what is: {:?}", drawn.keys().collect::<Vec<_>>()))
}

#[gpui_kit::test]
fn the_list_of_tabs_to_move_to_ends_inside_a_window_300_high_with_thirty_tabs_and_inside_one_that_is_tall(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[81, 82], "main", window, cx);
        for n in 0..30u32 {
            tab_of(&mut ws, &[200 + n], &format!("tab {n}"), window, cx);
        }
        // The tab with the pane is the one in front, as the menu of its pane is opened from it.
        ws.active = 0;
        ws
    });
    // As tall as it is where the window has room for all of it: the twelve tabs and the caption.
    let natural = open(cx, handle, &workspace, 1_400.0);
    assert!(natural[3] > 300.0 && natural[1] + natural[3] <= 1_400.0, "the list has its twelve tabs and is whole in a tall window: {natural:?}");

    // In a window 300 high, in one that is lower than the list by a few lines, and in one 640 high: the list ends inside the window.
    let mut outside = Vec::new();
    for height in [300.0, (natural[3] - 60.0).max(300.0), 640.0] {
        let card = open(cx, handle, &workspace, height);
        if card[1] + card[3] > height + 0.5 {
            outside.push((height, card));
        }
    }
    assert!(outside.is_empty(), "the list is {} high when nothing stops it; it ends under the foot of the window in these ((window height, its box)): {outside:?}", natural[3]);
}
