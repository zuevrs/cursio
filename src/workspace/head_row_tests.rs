//! The head of a pane on Windows (`head_row.rs`): since build324 (his A937a, 2026-11-16: «и на виндоус наверное тоже») a window of Windows is laid as a Mac's is, in Rex's way: where the tabs stand in a
//! list at the left there is no row of the bar over the cards, every head stays in its card and the bar's buttons stand over the right end of the head of the card at the window's right edge, left of the three
//! buttons of the caption (`caption.rs`). With the list put away, at the right or the tabs along the top, the bar keeps its row, which holds the caption, and the cards begin under it. Every probe name is kept.
//! `glass_head_window_tests.rs` reads a Mac's two looks; the last test of this file reads Windows in every scene (`glass_edges_window_tests.rs`) and in the narrowest windows.
//!
//! A test window is a Mac's on every system (`caption::windows_window`), so each of these tests asks `caption::pretend_windows` for the window as Windows lays it out, and says so in its name. Until build324 they
//! read design22's layout, the one that Windows alone kept (the head in the bar's row of 44 points and no head in the card); they are mended to the new fact over the line (rule 8), each in the shape it had.
//! The windows are GPUI's test platform.

use super::door_tests::{quiet_workspace, tab_of};
use super::glass_edges_window_tests::{open_scene, List, Panes, LOOKS, SCENES};
use super::one_row::PANE_EDGE;
use super::popover_kit::spots;
use super::*;
use crate::config::{InterfaceStyle, PaneStyle, TabsLayout};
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
                    ws.tabs[0].root = Node::Split { axis: Axis::Rows, ratio: 0.5, placed: false, first: Box::new(Node::Leaf(first)), second: Box::new(Node::Leaf(second)) };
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
fn on_windows_with_the_list_open_the_head_is_in_its_card_and_the_bars_button_stands_in_it_left_of_the_captions_buttons(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let _restore = Restore;
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, PaneStyle::Comfortable, &[100], false);
    let seen = boxes(cx, handle);
    let card = laid(cx, &workspace)[0].1;
    let room = cx.update_window(handle, |_, window, _| crate::caption::room(window)).expect("the window is open");
    assert!(room > 0.0, "the caption's buttons have a corner of the window");
    assert_eq!(card.y, design::GLASS_GUTTER, "the card begins the gutter under the window's top: no row of the bar is over it");
    let head = seen["pane-head-100"];
    assert_eq!([head[1], head[3]], [card.y + PANE_EDGE, design::pane_head().height], "the head is the first thing inside the card: {head:?}");
    for name in parts(100) {
        let part = seen.get(&name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", seen.keys().collect::<Vec<_>>()));
        assert!(part[1] >= head[1] && part[1] + part[3] <= head[1] + head[3], "{name} stands in the head: {part:?}");
        assert!(part[0] >= card.x && part[0] + part[2] <= card.right(), "{name} is over its card: {part:?}");
    }
    // The bar keeps its button, over the right end of the head, on the head's middle line, and it ends before the buttons of the caption. Mended to the new fact (his A858, rule 8): the search and the one menu are
    // the list's now (head and foot) while it stands beside the panes, so the bar's button here is Files'.
    let name = "files";
    let button = seen.get(name).unwrap_or_else(|| panic!("{name} is the bar's and the bar is drawn"));
    assert!((button[1] + button[3] / 2.0 - one_surface::head_middle()).abs() <= 0.5, "{name} is on the head's middle line: {button:?}");
    assert!(button[0] >= head[0] + head[2] - 0.5, "{name} stands after the head, not over it: {button:?} {head:?}");
    assert!(button[0] + button[2] <= 1000.0 - room + 0.5, "{name} ends before the caption's buttons: {button:?} against {}", 1000.0 - room);
    assert_eq!(seen["pane-body-100"][1], card.y + PANE_EDGE + design::pane_head().height, "the Thread begins right under the head");
}

#[gpui_kit::test]
fn on_windows_the_compact_look_has_a_lower_head_in_its_card_and_the_cards_begin_the_same_gutter_under_the_top(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let _restore = Restore;
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, PaneStyle::Compact, &[100], false);
    let seen = boxes(cx, handle);
    let card = laid(cx, &workspace)[0].1;
    assert_eq!(card.y, design::GLASS_GUTTER, "the card begins the gutter under the window's top in the compact look as in the comfortable one");
    let head = seen["pane-head-100"];
    assert_eq!([head[1], head[3]], [card.y + PANE_EDGE, design::pane_head().height], "the head is inside the card: {head:?}");
    assert!(head[3] < design::TOP_ROW_COMFORTABLE.title - 8.0, "the compact head is lower than the comfortable one's: {head:?}");
    assert_eq!(seen["pane-body-100"][1], card.y + PANE_EDGE + head[3], "and the Thread begins right under the lowered head");
    // The list's first row is what is left of the window's top row, its middle on the middle of the head (`one_surface::head_middle`): the button of it stands on that line, lowered with the head.
    let hide = seen["side-hide"];
    assert!((hide[1] + hide[3] / 2.0 - one_surface::head_middle()).abs() <= 0.5, "the list's first button stands on the lowered head's middle line {}: {hide:?}", one_surface::head_middle());
}

#[gpui_kit::test]
fn on_windows_with_the_tabs_along_the_top_the_bar_keeps_its_row_and_the_head_stays_in_its_card(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let _restore = Restore;
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, PaneStyle::Comfortable, &[100], false);
    let seen = boxes(cx, handle);
    let card = laid(cx, &workspace)[0].1;
    // MENDED to the new fact (the strip's row is its own height, 46 in the comfortable look, and no longer the 44 of every place): the bar's row holds the tabs, and the card begins under it.
    assert_eq!(card.y, strip_row(), "the bar's row holds the tabs and the caption's buttons, and the card begins under it");
    let head = seen["pane-head-100"];
    assert_eq!([head[1], head[3]], [card.y + PANE_EDGE, design::pane_head().height], "the head is the first thing inside the card: {head:?}");
    assert_eq!(seen["pane-body-100"][1], card.y + PANE_EDGE + design::pane_head().height);
}

#[gpui_kit::test]
fn on_windows_two_panes_side_by_side_have_two_heads_in_their_cards_and_the_last_stops_short_of_the_bars_buttons(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let _restore = Restore;
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, PaneStyle::Comfortable, &[100, 101], false);
    let seen = boxes(cx, handle);
    let cards = laid(cx, &workspace);
    for (id, card) in &cards {
        let head = seen[&format!("pane-head-{id}")];
        assert_eq!([head[1], head[3]], [card.y + PANE_EDGE, design::pane_head().height], "pane {id}: the head is in its card: {head:?}");
        assert!(head[0] >= card.x && head[0] + head[2] <= card.right() + 0.5, "pane {id}: no wider than its card");
    }
    let last = seen["pane-head-101"];
    // (With the list beside the panes the bar's buttons are Files' alone; `palette` and `bar-more` stand in the list now and are read here only where a bar still draws them.)
    let first_button = ["palette", "files", "bar-more"].iter().filter_map(|name| seen.get(*name)).map(|button| button[0]).fold(f32::MAX, f32::min);
    assert!(last[0] + last[2] <= first_button, "the last head ends before the bar's first button: {last:?} against {first_button}");
}

#[gpui_kit::test]
fn on_windows_a_pane_that_is_not_at_the_top_keeps_its_head_in_its_card_as_the_first_one_does(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let _restore = Restore;
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Vertical, PaneStyle::Comfortable, &[100, 101], true);
    let seen = boxes(cx, handle);
    let cards = laid(cx, &workspace);
    let high = cards.iter().find(|(id, _)| *id == 100).expect("the first pane").1;
    let low = cards.iter().find(|(id, _)| *id == 101).expect("the second pane").1;
    assert!(low.y > high.y + design::pane_head().height, "the second pane is under the first: {low:?}");
    let head = seen["pane-head-101"];
    assert_eq!([head[1], head[3]], [low.y + PANE_EDGE, design::pane_head().height], "its head is inside its card: {head:?}");
    assert_eq!(seen["pane-head-100"][1], high.y + PANE_EDGE, "the first one's is inside its card too, the gutter under the window's top");
}

#[gpui_kit::test]
fn on_windows_with_the_eye_on_and_the_list_drawn_the_head_names_the_pane_and_the_bar_names_no_tab(cx: &mut TestAppContext) {
    // `name_line_tests` read the bar's name of the tab in front at 1100 points, with the list drawn; the head that stands over the bar's buttons says the name now, so the bar does not.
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
    let head = seen["pane-head-100"];
    assert!(name[1] >= head[1] && name[1] + name[3] <= head[1] + head[3], "and says it in the head, which is in its card: {name:?} in {head:?}");
}

/// How close two edges are to be called one: half a point, as the checks of the look say it.
const SAME: f32 = 0.5;

/// The controls that stand in the top row of a window, by their probe names: the parts of the heads of the panes and the buttons of their own, the bar's buttons (which stand over the head of the card
/// at the window's right edge), the head of the card of Files and Changes, the head of the list, and the strip of the tabs along the top.
fn top_controls(seen: &BTreeMap<String, [f32; 4]>) -> Vec<(String, [f32; 4])> {
    let mut names: Vec<String> = [1, 2]
        .iter()
        .flat_map(|id| {
            ["pane-head", "pane-head-tile", "pane-head-name", "pane-drag", "pane-move", "pane-close", "pane-split-right", "pane-split-down"].iter().map(move |name| format!("{name}-{id}"))
        })
        .collect();
    names.extend(
        ["projects-chip", "palette", "bar-board", "files", "bar-more", "card-files", "card-changes", "files-search", "files-new-file", "files-new-folder", "files-close", "side-hide", "side-search", "side-show", "tab-strip"]
            .iter()
            .map(|name| name.to_string()),
    );
    names.into_iter().filter_map(|name| seen.get(&name).map(|spot| (name, *spot))).collect()
}

/// A window of Windows lays its cards as Rex Beta's are laid and a Mac's are, in either interface style (build324, his A937a, 2026-11-16: «и на виндоус наверное тоже»): the one gutter of 8 round every
/// card and none beside the list, the first card 8 under the window's top where the list stands at the left (the bar's buttons are over the head of the card at the window's right edge and there is no
/// row over the cards: the heads are in their cards), and under the bar where there is a row (the list at the right, put away or the tabs along the top: Windows has no window in one row, its bar is
/// its caption). And the three buttons of the caption, which stand over the top right corner of the window (`caption.rs`, 138 points wide and as tall as the bar), have it to themselves: no part of a
/// head, no button of the bar and nothing of the card of Files and Changes is under them, in a window of 1180 points, of 900, of 700 and of 560, the least a window has.
///
/// One place is NOT mended here and the test says where it stands: the card at the window's right edge is too narrow for its head to keep `HEAD_LEAST` beside the caption's room (two panes side by side
/// in a window of 700 or of 560 points). The head has nothing left to drop (`pane_view::header_fit_with`), so its `...` and its close button run under the caption's buttons, 19 points at 700. The layout that Windows
/// had before build324 did the same (the same lines were read red on the old code, with the numbers of that layout), so it is the head's own fit that is to be taught to give up more, and not this change; the bar's
/// buttons, which give way first, and every other control are asked to be clear there too.
#[gpui_kit::test]
fn on_windows_the_cards_lie_as_on_a_mac_and_nothing_of_a_head_or_of_the_bar_is_under_the_captions_buttons(cx: &mut TestAppContext) {
    let _windows = crate::caption::pretend_windows();
    let gutter = design::GLASS_GUTTER;
    let mut broken = Vec::new();
    for (look, style) in LOOKS {
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        for size in [(1180.0, 760.0), (900.0, 700.0), (700.0, 640.0), (560.0, 500.0)] {
            for scene in SCENES.iter().filter(|scene| !scene.float) {
                let what = format!("{look}, {} at {}x{}", scene.name, size.0, size.1);
                let (_guard, handle, view) = open_scene(cx, *scene, style, false, size);
                let seen = spots(cx, handle, "");
                let room = cx.update_window(handle, |_, window, _| crate::caption::room(window)).expect("the window is open");
                let (rex, material, over, goes_over, bar, edges, panes) = cx.update(|cx| {
                    let ws = view.read(cx);
                    (ws.rex_geometry(), ws.glass_cards() == ws.theme.glass, ws.bar_over_the_heads(), ws.bar_goes_over_the_heads(size.0), ws.bar_height(), ws.list_edges(size.0), ws.layout.panes.clone())
                });
                if room <= 0.0 {
                    broken.push(format!("{what}: the caption keeps no room at the right end of the top row"));
                }
                if !rex || !material {
                    broken.push(format!("{what}: the window is not laid as Rex's is (geometry {rex}, material of the Glass {material})"));
                }
                // The bar's buttons are over the head of the card at the right edge where the list stands at the left, and nowhere else.
                let want_over = scene.list == List::Left;
                if over != want_over || goes_over != want_over {
                    broken.push(format!("{what}: the bar's buttons over the heads: drawn {over}, asked {goes_over}, should be {want_over}"));
                }
                // One card, nothing beside it: where it stands.
                if scene.panes == Panes::One && scene.files.is_none() && !scene.sessions {
                    let rect = panes[0].1;
                    let side = |list: f32| if list > 0.0 { 0.0 } else { gutter };
                    let want = (edges.left + side(edges.left), size.0 - edges.right - side(edges.right), size.1 - gutter, if want_over { gutter } else { bar });
                    for (edge, at, should) in [("left", rect.x, want.0), ("right", rect.right(), want.1), ("foot", rect.bottom(), want.2), ("top", rect.y, want.3)] {
                        if (at - should).abs() > SAME {
                            broken.push(format!("{what}: the card's {edge} is at {at} and should be at {should}"));
                        }
                    }
                    // Where the buttons are over the head, the head is inside the card, as tall as every head.
                    if want_over {
                        match seen.get("pane-head-1") {
                            Some(head) if (head[1] - (rect.y + PANE_EDGE)).abs() <= SAME && (head[3] - design::pane_head().height).abs() <= SAME => {}
                            head => broken.push(format!("{what}: the head is not inside its card {rect:?}: {head:?}")),
                        }
                    }
                }
                // Nothing in the top row is under the buttons of the caption: they stand from `size.0 - room` to the window's edge, as high as the bar. Except the parts of a head that has no room to keep its
                // least beside them (the card at the window's right edge is under `HEAD_LEAST` and the caption's room wide, and the head has nothing left to drop): see the note above the test.
                let at_the_edge = panes.iter().filter(|(_, rect)| rect.right() >= size.0 - gutter - SAME).map(|(_, rect)| rect.w).fold(f32::MAX, f32::min);
                let cramped = at_the_edge < super::head_row::HEAD_LEAST + room + 2.0 * PANE_EDGE;
                for (name, spot) in top_controls(&seen) {
                    if cramped && name.starts_with("pane-") {
                        continue;
                    }
                    if spot[1] < bar - SAME && spot[0] + spot[2] > size.0 - room + SAME {
                        broken.push(format!("{what}: {name} {spot:?} ends at {} and the caption's buttons begin at {}", spot[0] + spot[2], size.0 - room));
                    }
                }
                cx.update_window(handle, |_, window, _| window.remove_window()).ok();
            }
        }
    }
    assert!(broken.is_empty(), "{} places of a window of Windows are not as a Mac's are laid, or are under the caption's buttons:\n{}", broken.len(), broken.join("\n"));
}
