//! The line `Move to window` in the menu that a running row of the Sessions list opens (`open_family_menu`): an agent that runs in this window is taken out into a window of its
//! own by it, as by the palette's command (`agent_window.rs`).

use super::session_flat_tests::panel_at_work;
use super::*;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_menu_of_a_running_row_has_the_line_that_takes_its_agent_out_into_a_window_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_at_work(cx, &[("Lead", "Claude Code"), ("Helper", "Codex")], Vec::new());
    let at = || gpui_kit::point(gpui_kit::px(120.0), gpui_kit::px(160.0));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_family_menu(2, at(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(drawn(cx, handle, "family-menu-").iter().any(|name| name == "family-menu-move-to-window"), "the helper's row has the line");
    click(cx, handle, "family-menu-", "family-menu-move-to-window");
    cx.run_until_parked();
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(!ws.panes.contains_key(&2), "the helper left this window");
        assert_eq!(ws.moved.iter().map(|seat| seat.pane).collect::<Vec<_>>(), [2], "it is in a window of its own");
        assert!(ws.panes.contains_key(&1), "and the Manager stayed");
    });
}
