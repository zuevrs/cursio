//! A pane that takes the place of another (the other screen of an agent, a Thread where a Terminal was) is named in the layout of the window at once, and not after the moment that the
//! window waits before it writes. A window that ends before then (it was killed, or it crashed) leaves the layout of before, which names a pane that the server has ended: the next start
//! finds the pane that took its place as one more at the end of the row, and the tab that was in front is another one. The windows are GPUI's test platform and the session is closed.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_layout_names_the_pane_that_took_the_place_of_another_as_soon_as_it_did(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |ws, cx| {
                ws.persist = true;
                ws.last_saved.clear();
                let new = ws.replace_pane(1, "true\r".to_string(), None, None, window, cx).expect("the pane is replaced");
                assert_ne!(new, 1, "another pane took the place");
                let saved: serde_json::Value = serde_json::from_str(&ws.last_saved).expect("the layout was handed over for writing as the pane was replaced, and says it as json");
                assert_eq!(
                    saved["tabs"][0]["root"]["leaf"]["pane"],
                    serde_json::json!(new),
                    "the saved tab holds the pane that took the place and not the one that was ended: {saved}"
                );
                // Nothing of this window is written after the test.
                ws.save_task = None;
                ws.persist = false;
            })
        })
        .expect("the window is open");
}
