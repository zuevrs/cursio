//! A pane that the person cannot see is read no file for (build102, t6): a program names a file or shared memory for a picture, the window reads
//! it, and what the window reads for is the panes of the tab in front. `tune_history` says it to each pane's store when a tab comes to the front
//! or goes behind; the store's own refusals are in `term_images_shared_tests.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;

/// Unusual numbers: a pane's number is the key of stores that every test of the binary shares.
const FRONT: PaneId = 6330;
const BEHIND: PaneId = 6331;

#[gpui_kit::test]
fn the_panes_of_the_tab_in_front_are_read_files_for_and_the_panes_of_the_tabs_behind_are_not(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FRONT], "front", window, cx);
        tab_of(&mut ws, &[BEHIND], "behind", window, cx);
        ws.active = 0;
        ws
    });
    handle
        .update(cx, |_, _, cx| {
            workspace.update(cx, |ws, cx| {
                let in_view = |ws: &Workspace, id: PaneId, cx: &gpui_kit::App| ws.panes[&id].terminal.read(cx).images.lock().unwrap().in_view();
                // Every pane starts as one that is seen: a pane that was just made is read for until the window has looked at where it is.
                assert!(in_view(ws, FRONT, cx) && in_view(ws, BEHIND, cx));
                ws.tune_history(cx);
                assert!(in_view(ws, FRONT, cx), "the tab in front is seen");
                assert!(!in_view(ws, BEHIND, cx), "a tab behind is not");
                // The other tab comes to the front: what was seen is not, and what was not is.
                ws.active = 1;
                ws.tune_history(cx);
                assert!(!in_view(ws, FRONT, cx) && in_view(ws, BEHIND, cx));
                ws.active = 0;
                ws.tune_history(cx);
                assert!(in_view(ws, FRONT, cx) && !in_view(ws, BEHIND, cx));
            })
        })
        .expect("the window is open");
}
