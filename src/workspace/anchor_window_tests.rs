//! The way `terminal.grid_anchor` (b3505) reaches the panes of a window: a pane that is open takes the anchor when it moves, with no restart, and a pane that is made after it has the anchor from
//! its first frame. Where a pane then paints its rows is in `cursor_kit/window_tests/anchor_walk.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::GridAnchor;
use gpui_kit::TestAppContext;

/// The anchor that the pane's view lays its rows out by.
fn anchor_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> GridAnchor {
    cx.update(|cx| workspace.read(cx).panes[&pane].view.read(cx).anchor)
}

fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>, text: &str) {
    let config = Config::parse(text).expect("a file that the config reads");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config, cx)));
}

#[gpui_kit::test]
fn the_anchor_reaches_the_panes_that_are_open_and_the_pane_that_is_made_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[74, 75], "two", window, cx);
        ws
    });
    assert!(
        anchor_of(cx, &workspace, 74) == GridAnchor::Top && anchor_of(cx, &workspace, 75) == GridAnchor::Top,
        "a window whose file says nothing keeps the spare height of a pane under its rows, as it always did"
    );
    say(cx, &workspace, "[terminal]\ngrid_anchor = \"bottom\"\n");
    assert!(
        anchor_of(cx, &workspace, 74) == GridAnchor::Bottom && anchor_of(cx, &workspace, 75) == GridAnchor::Bottom,
        "every pane that was open is anchored at the bottom from the moment the setting moves"
    );
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| tab_of(ws, &[76], "later", window, cx))).expect("the window is open");
    assert_eq!(anchor_of(cx, &workspace, 76), GridAnchor::Bottom, "a pane that is made after the setting has it from its first frame");
    say(cx, &workspace, "[terminal]\ngrid_anchor = \"top\"\n");
    let back = [74, 75, 76].map(|pane| anchor_of(cx, &workspace, pane));
    assert_eq!(back, [GridAnchor::Top; 3], "and all of them are at the top again when it is turned back");
}
