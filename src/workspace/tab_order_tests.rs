//! The way Tab goes across the window follows where things are on the screen: the tab strip, the panel at the left, the panes, the panel at
//! the right. The panel at the right is painted before the panes (they are drawn over what is round them) and Tab goes by what was painted
//! first, so its stops used to come between the tab strip and the head of the pane: from the strip to the far right, and back to the middle.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

/// The name of the stop that holds the keyboard after each of `presses` presses of Tab, in a window that has a tab, its pane and the
/// Files panel at the right.
fn walk_with_the_panel_open(cx: &mut TestAppContext, presses: usize) -> Vec<Option<String>> {
    let (_guard, handle, _view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-f", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().run_until_parked();
    (0..presses)
        .map(|_| {
            cx.update_window(handle, |_, window, cx| {
                window.press("tab", cx);
                window.render_frame(cx);
                window.render_frame(cx);
                controls::stop_here(window)
            })
            .expect("the window is open")
        })
        .collect()
}

#[gpui_kit::test]
fn tab_goes_from_the_tab_strip_to_the_pane_and_only_then_to_the_panel_at_the_right(cx: &mut TestAppContext) {
    let walked = walk_with_the_panel_open(cx, 40);
    let named: Vec<&str> = walked.iter().map(|name| name.as_deref().unwrap_or("none")).collect();
    let strip = named.iter().position(|name| *name == "tab-0").unwrap_or_else(|| panic!("Tab reaches the tab in front: {named:?}"));
    let after = &named[strip + 1..];
    let head = after.iter().position(|name| name.starts_with("pane-head-")).unwrap_or_else(|| panic!("Tab reaches the head of the pane: {named:?}"));
    let panel = after.iter().position(|name| name.starts_with("card-") || name.starts_with("files-")).unwrap_or_else(|| panic!("Tab reaches the panel: {named:?}"));
    assert!(head < panel, "the pane comes before the panel at the right, as they stand on the screen: {named:?}");
}
