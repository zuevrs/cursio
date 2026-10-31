//! A tab that was split many times over comes back in the window, with every pane, and is drawn (`fix150`, b462; Tern 0.9.6 fixed "tabs
//! split over 32 levels deep keep their sessions"). The tree of panes is a tree of boxes inside boxes, and the window draws it, finds a
//! pane in it and walks it again and again, so a tree that is deeper than the ones a person makes by hand is the place to look for a limit.
//! The windows are GPUI's test platform and the session is closed: nothing is spawned.

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::config::{AxisState, NodeState};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use std::collections::BTreeMap;

/// A tree of `depth` splits, each holding a pane and the next split, the last holding two: `depth + 1` panes, numbered from 1.
pub(super) fn deep(depth: u32) -> NodeState {
    let mut node = NodeState::Leaf { pane: depth + 1, cwd: None };
    for pane in (1..=depth).rev() {
        let axis = if pane % 2 == 0 { AxisState::Columns } else { AxisState::Rows };
        node = NodeState::Split { axis, ratio: 0.5, first: Box::new(NodeState::Leaf { pane, cwd: None }), second: Box::new(node) };
    }
    node
}

/// A layout of one tab split `depth` times over, the pane at the far end in front.
fn layout(depth: u32) -> State {
    State {
        server_id: 999_999,
        active: 0,
        tabs: vec![TabState {
            root: deep(depth),
            focused: depth + 1,
            name: Some("deep".to_string()),
            kept_with: None,
            pinned: false,
            zoomed: None,
            marks: BTreeMap::new(),
            managers: Vec::new(),
            agents: BTreeMap::new(),
            floats: Vec::new(),
            panel: None,
        }],
        ..State::default()
    }
}

/// The window restores the layout and draws it twice, the second time after the clock has let the easing go by.
fn comes_back_and_is_drawn(cx: &mut TestAppContext, depth: u32) {
    let state = layout(depth);
    let (_guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(ws.tabs.len(), 1, "depth {depth}: the tab is gone");
        assert_eq!(ws.tabs[0].root.leaves().len() as u32, depth + 1, "depth {depth}: panes are gone");
        assert!(ws.tabs[0].root.leaves().iter().all(|pane| ws.panes.contains_key(pane)), "depth {depth}: a pane of the tree has no view");
    });
}

#[gpui_kit::test]
fn a_tab_split_forty_times_over_comes_back_and_is_drawn(cx: &mut TestAppContext) {
    comes_back_and_is_drawn(cx, 40);
}

#[gpui_kit::test]
fn a_tab_split_sixty_times_over_comes_back_and_is_drawn(cx: &mut TestAppContext) {
    comes_back_and_is_drawn(cx, 60);
}

#[gpui_kit::test]
fn a_tab_split_a_hundred_times_over_comes_back_and_is_drawn(cx: &mut TestAppContext) {
    comes_back_and_is_drawn(cx, 100);
}

#[gpui_kit::test]
fn a_tab_split_two_hundred_times_over_comes_back_and_is_drawn(cx: &mut TestAppContext) {
    comes_back_and_is_drawn(cx, 200);
}
