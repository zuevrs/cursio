//! A split of a pane that has no room for two is refused before a pane is started (b4533): the tree is as it was, no pane is made, and one line says why. The room is the one that
//! `layout::room_to_split` asks of the pane that is split, in the place that the window lays it out in. GPUI's test window; the panes are stand-ins that the server does not know.

use super::split_motion_window_tests::{A, open, split};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn leaves(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].root.leaves()
    })
}

/// How many panes the window holds: the ones that a split would have started are among them.
fn held(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).panes.len())
}

/// The places of the panes of the tab in front, laid out as the window lays them out.
fn places(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> Vec<Rect> {
    cx.update_window(handle, |_, window, cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].root.layout(ws.panes_area(window), pane_gap()).panes.into_iter().map(|(_, rect)| rect).collect()
    })
    .expect("the window is open")
}

/// The newest pane is split again and again, as a person does who keeps pressing the key, until a split is refused: a window has the room for a few panes in a row, and not for ever.
fn keeps_splitting(cx: &mut TestAppContext, axis: Axis) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[A]]);
    let mut made = 0;
    let mut refused = false;
    for _ in 0..16 {
        let (before, held_before) = (leaves(cx, &view), held(cx, &view));
        split(cx, handle, &view, axis);
        let after = leaves(cx, &view);
        if after.len() == before.len() {
            assert_eq!(after, before, "{axis:?}: a split that is refused leaves the tree as it was");
            assert_eq!(held(cx, &view), held_before, "{axis:?}: and starts no pane");
            let words = cx.update(|cx| view.read(cx).notice_text_for_test()).unwrap_or_default();
            assert!(words.starts_with("No room to split"), "{axis:?}: one line says why: {words:?}");
            refused = true;
            break;
        }
        made += 1;
        assert_eq!(after.len(), before.len() + 1, "{axis:?}: a split that is made adds one pane");
        for rect in places(cx, handle, &view) {
            let along = if axis == Axis::Columns { rect.w } else { rect.h };
            assert!(along >= layout::MIN_PANE, "{axis:?}: no pane is left narrower than a divider may leave it, and one is {along}");
        }
    }
    assert!(made >= 1, "{axis:?}: a window of this size has the room for a second pane");
    assert!(refused, "{axis:?}: a pane that was split {made} times in a row is still being split");
}

#[gpui_kit::test]
fn a_pane_that_has_no_room_for_two_columns_is_not_split_and_no_pane_is_started(cx: &mut TestAppContext) {
    keeps_splitting(cx, Axis::Columns);
}

#[gpui_kit::test]
fn a_pane_that_has_no_room_for_two_rows_is_not_split_and_no_pane_is_started(cx: &mut TestAppContext) {
    keeps_splitting(cx, Axis::Rows);
}
