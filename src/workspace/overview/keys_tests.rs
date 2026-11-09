//! Tab in the overview: it stays inside it and goes round there. It neither closes the overview nor goes on to the tabs and panes under it (a
//! stop there is covered, and the keys that the overview hears took it away). The Board has no buttons of its own to walk (the choice of form
//! went with the Grid), so the overview itself is its one stop.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window of two tabs with the Board open over them, and drawn.
fn opened(cx: &mut TestAppContext) -> Opened {
    let opened = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        tab_of(&mut ws, &[2], "two", window, cx);
        ws.active = 0;
        ws.open_overview(window, cx);
        ws
    });
    for _ in 0..2 {
        cx.update_window(opened.1, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }
    opened
}

/// Where the keyboard is after each of `presses` presses of `keys`, and whether the overview is still open.
fn walked(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, keys: &str, presses: usize) -> Vec<(String, bool)> {
    (0..presses)
        .map(|_| {
            cx.update_window(handle, |_, window, cx| {
                window.press(keys, cx);
                window.render_frame(cx);
                (controls::stop_here(window).unwrap_or_else(|| "none".to_string()), workspace.read(cx).overview.is_some())
            })
            .expect("the window is open")
        })
        .collect()
}

#[gpui_kit::test]
fn tab_in_the_overview_goes_round_inside_it_and_never_to_what_it_covers(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = opened(cx);
    let walk = walked(cx, handle, &workspace, "tab", 12);
    assert!(walk.iter().all(|(_, open)| *open), "Tab put the overview away: {walk:?}");
    let names: Vec<&str> = walk.iter().map(|(name, _)| name.as_str()).collect();
    assert!(
        names.iter().all(|name| !name.starts_with("tab-") && !name.starts_with("pane-head") && !name.starts_with("overview-board") && !name.starts_with("overview-grid")),
        "Tab went to what the overview covers, or to a button of the choice of form that is gone: {names:?}"
    );
    let back = walked(cx, handle, &workspace, "shift-tab", 12);
    assert!(back.iter().all(|(_, open)| *open), "Shift-Tab put the overview away: {back:?}");
}
