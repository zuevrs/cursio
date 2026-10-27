//! The two split buttons at the left of the search (`t1`, "splits in the header"): they stand in the right side of the bar before the search,
//! in a window that the layout button is drawn in (480 points and up, `layout_button_drawn`), they split the pane that has the keyboard by
//! the very command that ⌘D and ⇧⌘D are, and the bar gives them up after the project's chip and before the new task and the files' button
//! (`bar_keeps`). The windows are GPUI's test platform; `header_split_gui.sh` and its pictures run the same in the real window.

use super::bar::{bar_keeps, layout_button_drawn};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots};
use super::*;
use crate::config::TabsLayout;
use crate::controls;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with the one tab of `panes` panes side by side, the tabs along the top or in the list as `layout` says.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, panes: &[PaneId]) -> Scene {
    let panes = panes.to_vec();
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = layout;
                tab_of(&mut ws, &panes, "work", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    settle(cx);
    (guard, handle, view)
}

/// Time passes for what eases in, and what was asked away from the window comes back.
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

fn resize_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
}

fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

/// What the panes of the tab in front are, as a shape: `|` for a split into columns, `-` for rows, a number for a pane.
fn shape(node: &Node) -> String {
    match node {
        Node::Leaf(id) => id.to_string(),
        Node::Split { axis: Axis::Columns, first, second, .. } => format!("({}|{})", shape(first), shape(second)),
        Node::Split { axis: Axis::Rows, first, second, .. } => format!("({}-{})", shape(first), shape(second)),
    }
}

/// The panes that a split made are of a server that does not exist: the window is told so, as the other tests of the tabs tell it.
fn forget_the_server(workspace: &Entity<Workspace>, cx: &mut TestAppContext) {
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            for id in ws.tabs.iter().flat_map(|tab| tab.root.leaves()) {
                ws.session.unregister(id);
            }
        })
    });
}

#[gpui_kit::test]
fn the_two_buttons_stand_before_the_search_in_one_row_with_it_and_say_what_the_pane_heads_say(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Horizontal, &[1]);
    let all = boxes(cx, handle);
    let (right, down, search) = (all["bar-split-right"], all["bar-split-down"], all["palette"]);
    // Both are buttons of the bar's own size, on the line of the search, the one that splits to the right first.
    for (name, button) in [("bar-split-right", right), ("bar-split-down", down)] {
        assert!(near(button[2], controls::ICON_BUTTON) && near(button[3], controls::ICON_BUTTON), "{name}: {button:?}");
        assert!(near(button[1], search[1]), "{name} is on the line of the search: {button:?} {search:?}");
    }
    assert!(right[0] + right[2] <= down[0] && down[0] + down[2] <= search[0], "right, down, then the search: {right:?} {down:?} {search:?}");
    // A gap of the group's own (4 points) between each, as the search and the new task have.
    assert!(near(down[0] - (right[0] + right[2]), controls::XS) && near(search[0] - (down[0] + down[2]), controls::XS), "{right:?} {down:?} {search:?}");
}

#[gpui_kit::test]
fn they_are_drawn_where_the_layout_button_is_and_not_under_480_points(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 700.0, TabsLayout::Horizontal, &[1]);
    for (width, drawn) in [(700.0, true), (560.0, true), (481.0, true), (480.0, true), (479.0, false), (420.0, false), (360.0, false)] {
        resize_to(cx, handle, width);
        let all = boxes(cx, handle);
        assert_eq!(layout_button_drawn(width), drawn, "{width}: the rule of the layout button");
        for name in ["bar-split-right", "bar-split-down"] {
            assert_eq!(all.contains_key(name), drawn, "{width}: {name} in {:?}", all.keys().collect::<Vec<_>>());
        }
        // The search is there at every width, as it always was.
        assert!(all.contains_key("palette"), "{width}");
    }
}

#[gpui_kit::test]
fn the_project_gives_way_to_the_buttons_and_nothing_else_is_given_up_for_them(cx: &mut TestAppContext) {
    // Tabs along the top: the project's chip needs 56 points more now, so it goes under 578 (it went under 522), and from 480 up the new
    // task, the door, the files' button and the two buttons are all there. Where the chip goes the buttons stay.
    let (_guard, handle, _workspace) = open(cx, 700.0, TabsLayout::Horizontal, &[1]);
    for (width, project) in [(900.0, true), (700.0, true), (579.0, true), (578.0, true), (577.0, false), (560.0, false), (522.0, false), (480.0, false)] {
        resize_to(cx, handle, width);
        let all = boxes(cx, handle);
        assert_eq!(all.contains_key("projects-chip"), project, "{width}: {:?}", all.keys().collect::<Vec<_>>());
        for name in ["bar-split-right", "bar-split-down", "bar-new-task", "files", "palette", "bar-more"] {
            assert!(all.contains_key(name), "{width}: {name} is kept");
        }
        // The right side ends 12 points from the edge, and the strip of tabs stops where the right side begins.
        let (more, strip) = (all["bar-more"], all["tab-strip"]);
        assert!(more[0] + more[2] <= width - 12.0 + 0.5, "{width}: {more:?}");
        let begins = all.get("projects-chip").map_or(all["bar-split-right"][0], |chip| chip[0]);
        assert!(strip[0] + strip[2] <= begins + 0.5, "{width}: the strip stops where the right side begins ({begins})");
    }
}

#[gpui_kit::test]
fn a_press_on_each_splits_the_pane_that_has_the_keyboard_as_the_keys_do(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, &[1]);
    boxes(cx, handle);
    click(cx, handle, "", "bar-split-right");
    forget_the_server(&workspace, cx);
    let after_right = cx.update(|cx| workspace.read(cx).tabs[0].root.clone());
    assert_eq!(after_right.leaves().len(), 2);
    assert!(matches!(after_right, Node::Split { axis: Axis::Columns, .. }), "split to the right: columns, {}", shape(&after_right));
    // The new pane has the keyboard, as it has after ⌘D; a press on the other button splits THAT one, downward.
    let new = cx.update(|cx| workspace.read(cx).tabs[0].focused);
    assert_ne!(new, 1);
    click(cx, handle, "", "bar-split-down");
    forget_the_server(&workspace, cx);
    let (root, focused) = cx.update(|cx| (workspace.read(cx).tabs[0].root.clone(), workspace.read(cx).tabs[0].focused));
    assert_eq!(root.leaves().len(), 3);
    let rows = format!("({new}-{focused})");
    assert!(shape(&root).contains(&rows), "the pane that had the keyboard is split into rows: {} ({rows})", shape(&root));
}

#[gpui_kit::test]
fn the_buttons_and_the_keys_are_one_command(cx: &mut TestAppContext) {
    // The keys: the action that ⌘D carries, in a window where the keyboard is in a pane. The shape of what each makes is the same.
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, &[1]);
    boxes(cx, handle);
    click(cx, handle, "", "bar-split-right");
    forget_the_server(&workspace, cx);
    let by_button = cx.update(|cx| shape_without_ids(&workspace.read(cx).tabs[0].root));
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.on_split_right(&SplitRight, window, cx));
    })
    .expect("the window is open");
    forget_the_server(&workspace, cx);
    let by_key = cx.update(|cx| shape_without_ids(&workspace.read(cx).tabs[0].root));
    // The second split is of the new pane, so the shapes differ by one level: the key's tree is the button's with one more split at the end.
    assert_eq!(by_button, "(#|#)");
    assert_eq!(by_key, "(#|(#|#))");
}

fn shape_without_ids(node: &Node) -> String {
    let text = shape(node);
    let mut out = String::new();
    let mut digits = false;
    for c in text.chars() {
        if c.is_ascii_digit() {
            if !digits {
                out.push('#');
            }
            digits = true;
        } else {
            digits = false;
            out.push(c);
        }
    }
    out
}

#[test]
fn the_bar_keeps_the_buttons_after_the_project_and_before_the_new_task() {
    // Where the buttons are drawn the bar has 240 points at the least for its right side (a window of 480 with the strip), and the arithmetic
    // of `bar_narrow_tests` says the rest: the project at 338, the buttons at 228, the new task and the door at 172, the files at 100.
    let at = |room: f32| bar_keeps(room);
    assert!(at(338.0).project && at(338.0).splits);
    assert!(!at(337.0).project && at(337.0).splits);
    assert!(at(228.0).splits && !at(227.0).splits && at(227.0).tasks);
    assert!(at(172.0).tasks && !at(171.0).tasks && at(171.0).files);
    assert!(at(100.0).files && !at(99.0).files);
}

#[gpui_kit::test]
fn a_window_with_the_list_of_tabs_has_the_buttons_in_the_bar_too(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 800.0, TabsLayout::Vertical, &[1]);
    let all = boxes(cx, handle);
    assert!(all.contains_key("side-eye"), "the list is drawn: {:?}", all.keys().collect::<Vec<_>>());
    for name in ["bar-split-right", "bar-split-down"] {
        assert!(all.contains_key(name), "{name} in {:?}", all.keys().collect::<Vec<_>>());
    }
    assert!(all["bar-split-right"][0] > all["side-eye"][0], "in the bar, at the right of the list");
}
