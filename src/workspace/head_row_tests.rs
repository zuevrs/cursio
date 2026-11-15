//! The head of a pane in the bar's row (`design22_one_row_chrome`, the owner's way A): with the tabs in a list at the left the mark, the name, the chips and the buttons of the
//! pane at the top are drawn IN the bar's row (one row of 44 points, 38 in the compact look) and none of them inside the card, which begins right under the row, so a
//! Thread has the head's 36 points back. Every probe name is kept. With the list put away, the tabs along the top or a pane that is not at the top the head stays in its card.
//! The windows are GPUI's test platform.
//!
//! This is the layout of a WINDOW OF WINDOWS now (`design34_classic_the_same_rounds`): a Mac has no row of the bar over its cards in either style, its heads stay in their cards and the
//! bar's buttons stand over the right end of the head of the card at the window's right edge (`head_row.rs`, `glass_head_window_tests.rs` reads it in both looks). These tests used to
//! read a Mac's Classic, which had the row; a test window is a Mac's on every system (`caption::windows_window`), so each of them asks `caption::pretend_windows` for the window as
//! Windows lays it out, and says so in its name. Nothing of the layout changed for Windows.

use super::door_tests::{quiet_workspace, tab_of};
use super::one_row::PANE_EDGE;
use super::popover_kit::spots;
use super::*;
use crate::config::{PaneStyle, TabsLayout};
use crate::design;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// Puts the look back when a test is done: in the test binary the style is a thread's own, and a thread may run more than one test.
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        design::set_pane_style(PaneStyle::Comfortable);
    }
}

/// A window `width` points wide whose front tab holds the panes `panes` side by side (`stacked`: one over the other), the tabs laid out as `layout` says, in the `style`
/// look of the heads.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, style: PaneStyle, panes: &[PaneId], stacked: bool) -> Scene {
    let guard = crate::probe::lock_window();
    design::set_pane_style(style);
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let panes = panes.to_vec();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = layout;
                tab_of(&mut ws, &panes, "front", window, cx);
                if stacked && let [first, second] = panes[..] {
                    ws.tabs[0].root = Node::Split { axis: Axis::Rows, ratio: 0.5, first: Box::new(Node::Leaf(first)), second: Box::new(Node::Leaf(second)) };
                }
                tab_of(&mut ws, &[500], "other", window, cx);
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

/// Every control that the last frame drew, by name: its left and top edge, its width and its height. Two frames: the bar's buttons are measured by the first and
/// the heads are laid against what it found by the second.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "");
    spots(cx, handle, "")
}

/// Where the panes of the front tab were laid out in the last frame.
fn laid(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(PaneId, Rect)> {
    cx.update(|cx| workspace.read(cx).layout.panes.clone())
}

/// The names of the head's parts that a script presses or reads.
fn parts(id: PaneId) -> Vec<String> {
    ["pane-head-tile", "pane-head-name", "pane-drag", "pane-move", "pane-close"].iter().map(|name| format!("{name}-{id}")).collect()
}

#[gpui_kit::test]
fn on_windows_with_the_list_open_the_head_is_in_the_bars_row_and_the_card_has_none(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let _restore = Restore;
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, PaneStyle::Comfortable, &[100], false);
    let seen = boxes(cx, handle);
    let card = laid(cx, &workspace)[0].1;
    assert_eq!(card.y, BAR_HEIGHT, "the card begins under the row, where it always did");
    let head = seen["pane-head-100"];
    assert_eq!([head[1], head[3]], [0.0, BAR_HEIGHT], "the head is the row: from the window's top edge, as tall as the bar: {head:?}");
    assert_eq!(head[0], card.x, "and it begins where the card does");
    for name in parts(100) {
        let part = seen.get(&name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", seen.keys().collect::<Vec<_>>()));
        assert!(part[1] >= 0.0 && part[1] + part[3] <= BAR_HEIGHT, "{name} stands in the bar's row: {part:?}");
        assert!(part[0] >= card.x && part[0] + part[2] <= card.right(), "{name} is over its card: {part:?}");
    }
    // The bar keeps its buttons, at the right of the head and in the same row. Mended to the new fact (his A858, rule 8): the search and the one menu are the list's now (head and
    // foot) while it stands beside the panes, so the bar's button here is Files'.
    for name in ["files"] {
        let button = seen.get(name).unwrap_or_else(|| panic!("{name} is the bar's and the bar is drawn"));
        assert!(button[1] + button[3] <= BAR_HEIGHT, "{name} is in the row: {button:?}");
        assert!(button[0] >= head[0] + head[2] - 0.5, "{name} stands after the head, not over it: {button:?} {head:?}");
    }
    // The card has no head: what it holds begins at its border.
    assert_eq!(seen["pane-body-100"][1], card.y + PANE_EDGE, "the Thread begins right under the row: {:?}", seen["pane-body-100"]);
}

#[gpui_kit::test]
fn on_windows_the_compact_look_lowers_the_row_with_the_head_and_the_lights_follow(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let _restore = Restore;
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, PaneStyle::Compact, &[100], false);
    let seen = boxes(cx, handle);
    let row = design::TOP_ROW_COMPACT.bar;
    assert_eq!(laid(cx, &workspace)[0].1.y, row, "the cards begin under the lowered row");
    assert_eq!([seen["pane-head-100"][1], seen["pane-head-100"][3]], [0.0, row], "the head is the lowered row: {:?}", seen["pane-head-100"]);
    assert_eq!(seen["pane-body-100"][1], row + PANE_EDGE, "and the Thread has the head's 32 points back as well as the bar's six");
    assert_eq!(cx.update(|cx| workspace.read(cx).sidebar.one_row.lights.get()), row / 2.0, "the window's buttons are centred in the lowered row");
    assert!(seen["side-hide"][1] + seen["side-hide"][3] <= row, "the list's first row is the same row: {:?}", seen["side-hide"]);
}

#[gpui_kit::test]
fn on_windows_with_the_tabs_along_the_top_the_head_stays_in_its_card(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let _restore = Restore;
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, PaneStyle::Comfortable, &[100], false);
    let seen = boxes(cx, handle);
    let card = laid(cx, &workspace)[0].1;
    let head = seen["pane-head-100"];
    assert_eq!([head[1], head[3]], [card.y + PANE_EDGE, design::pane_head().height], "the head is the first thing inside the card: {head:?}");
    assert_eq!(seen["pane-body-100"][1], card.y + PANE_EDGE + design::pane_head().height);
}

#[gpui_kit::test]
fn on_windows_two_panes_side_by_side_have_two_heads_in_the_row_and_the_last_stops_short_of_the_bars_buttons(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let _restore = Restore;
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, PaneStyle::Comfortable, &[100, 101], false);
    let seen = boxes(cx, handle);
    let cards = laid(cx, &workspace);
    for (id, card) in &cards {
        let head = seen[&format!("pane-head-{id}")];
        assert_eq!([head[1], head[3]], [0.0, BAR_HEIGHT], "pane {id}: the head is in the row: {head:?}");
        assert_eq!(head[0], card.x, "pane {id}: over its own card");
        assert!(head[0] + head[2] <= card.right() + 0.5, "pane {id}: no wider than its card");
    }
    let last = seen["pane-head-101"];
    // (With the list beside the panes the bar's buttons are Files' alone; `palette` and `bar-more` stand in the list now and are read here only where a bar still draws them.)
    let first_button = ["palette", "files", "bar-more"].iter().filter_map(|name| seen.get(*name)).map(|button| button[0]).fold(f32::MAX, f32::min);
    assert!(last[0] + last[2] <= first_button, "the last head ends before the bar's first button: {last:?} against {first_button}");
}

#[gpui_kit::test]
fn on_windows_a_pane_that_is_not_at_the_top_keeps_its_head_in_its_card(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let _restore = Restore;
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, PaneStyle::Comfortable, &[100, 101], true);
    let seen = boxes(cx, handle);
    let cards = laid(cx, &workspace);
    let low = cards.iter().find(|(id, _)| *id == 101).expect("the second pane").1;
    assert!(low.y > BAR_HEIGHT, "the second pane is under the first: {low:?}");
    let head = seen["pane-head-101"];
    assert_eq!([head[1], head[3]], [low.y + PANE_EDGE, design::pane_head().height], "its head is inside its card: {head:?}");
    assert_eq!(seen["pane-head-100"][1], 0.0, "the first one's is in the row");
}

#[gpui_kit::test]
fn on_windows_with_the_eye_on_and_the_list_drawn_the_head_in_the_row_names_the_pane_and_the_bar_names_no_tab(cx: &mut TestAppContext) {
    // `name_line_tests` read the bar's name of the tab in front at 1100 points, with the list drawn; the head that stands in the bar's row says the name now, so the bar does not.
    let _windows = crate::caption::pretend_windows();
    let _restore = Restore;
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, PaneStyle::Comfortable, &[100], false);
    workspace.update(cx, |ws, cx| {
        ws.sidebar.activity = true;
        cx.notify();
    });
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("side-tab-0"), "the list has no row for a shell with the eye on: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(!seen.contains_key("side-front-name-0"), "the bar names no tab: {:?}", seen.keys().collect::<Vec<_>>());
    let name = seen.get("pane-head-name-100").unwrap_or_else(|| panic!("the head says the pane's name: {:?}", seen.keys().collect::<Vec<_>>()));
    assert!(name[1] + name[3] <= BAR_HEIGHT, "and says it in the bar's row: {name:?}");
}
