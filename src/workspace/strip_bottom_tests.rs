//! The strip of the horizontal tabs at the window's foot (`strip_at = "bottom"`, his A1039f: «у них можно даже снизу табы показывать»), in windows of GPUI's test platform with stand-in panes (tab N,
//! counting from 0, holds the pane numbered 100 + N). With `tabs = "horizontal"` the strip is the LAST row of the window, under the panes, and the bar at the top keeps the traffic lights' room, the project and the
//! bar's buttons; the plus, the list of all tabs that stands for the folded ones and the drag of a tab work at the foot as they do at the top; a strip along the top is as it was; and with the list of the vertical tabs
//! the key changes nothing. What hides the strip (`tabs_hide = "auto"`) is `strip_hide_tests.rs`.

use super::popover_kit::spots;
use super::sidebar_hide_tests::{GUTTER, Scene, draw, edit, open_with, press_named, read, resize_to, settle};
use super::*;
use crate::config::{StripAt, TabsHide, TabsLayout};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};
use std::collections::BTreeMap;

/// The height of every window of these tests (`sidebar_hide_tests::open_with`).
pub(super) const WINDOW_HEIGHT: f32 = 700.0;
/// How far the rounding of a layout to whole points may move an edge.
const ROUNDING: f32 = 0.6;

/// A window `width` points wide with `count` tabs, the tabs along the top or in the list as `tabs` says, the strip where `at` says and hiding as `hide` says; drawn until the strip has measured its room and used it.
pub(super) fn strip_scene(cx: &mut TestAppContext, width: f32, count: u32, tabs: TabsLayout, at: StripAt, hide: TabsHide) -> Scene {
    let scene = open_with(cx, width, count, move |config| {
        config.tabs = tabs;
        config.strip_at = at;
        config.tabs_hide = hide;
    });
    frames(cx, scene.1);
    scene
}

/// The frames that measure the strip and use what they measured are drawn.
pub(super) fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..3 {
        draw(cx, handle);
    }
}

/// The config is told the place of the strip (and how it hides), as `apply_config` is when the shell has saved the pick of the row of Settings or the command of the palette.
pub(super) fn set_place(cx: &mut TestAppContext, workspace: &Entity<Workspace>, handle: AnyWindowHandle, at: StripAt, hide: TabsHide) {
    edit(cx, workspace, |ws, cx| {
        let config = Config { strip_at: at, tabs_hide: hide, ..ws.config.clone() };
        ws.apply_config(&config, cx);
    });
    settle(cx);
    frames(cx, handle);
}

/// The box of what a frame drew under this exact name.
pub(super) fn spot(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> [f32; 4] {
    let all = spots(cx, handle, name);
    *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()))
}

/// Every named box of the last frame.
pub(super) fn all_boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "")
}

/// Whether `inner` lies inside `outer` (`[x, y, w, h]`), within the rounding of a layout.
pub(super) fn inside(inner: [f32; 4], outer: [f32; 4]) -> bool {
    inner[0] >= outer[0] - ROUNDING && inner[1] >= outer[1] - ROUNDING && inner[0] + inner[2] <= outer[0] + outer[2] + ROUNDING && inner[1] + inner[3] <= outer[1] + outer[3] + ROUNDING
}

/// The top and the bottom of the panes, as the last frame laid them out.
pub(super) fn panes_span(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (f32, f32) {
    read(cx, workspace, |ws| {
        let top = ws.layout.panes.iter().map(|(_, rect)| rect.y).fold(f32::MAX, f32::min);
        let bottom = ws.layout.panes.iter().map(|(_, rect)| rect.y + rect.h).fold(f32::MIN, f32::max);
        (top, bottom)
    })
}

/// The panes of the tabs in the order of the strip: what the window keeps (and writes) as the order of the tabs.
fn order(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<PaneId> {
    read(cx, workspace, |ws| ws.tabs.iter().flat_map(|tab| tab.root.leaves()).collect())
}

fn middle_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    let [x, y, w, h] = spot(cx, handle, name);
    (x + w / 2.0, y + h / 2.0)
}

pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to the place with the button down, and a frame is drawn there.
pub(super) fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseMoveEvent { position: point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

pub(super) fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseUpEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
    frames(cx, handle);
}

#[gpui_kit::test]
fn the_strip_at_the_bottom_is_the_last_row_of_the_window_under_the_panes_and_the_bar_keeps_its_own(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Never);
    // The bar at the top has no strip in it and is the title row; the row at the foot has its own height (both are 42 now, and were one `bar_row()` of 44 before the places had a height each).
    let (bar, row) = (bar_row(), foot_row());
    let foot = spot(cx, handle, "strip-foot");
    // The window is 700 high: the row is the last `foot_row()` of it, as wide as the window.
    assert!((foot[0]).abs() <= ROUNDING && (foot[2] - 1000.0).abs() <= ROUNDING, "as wide as the window: {foot:?}");
    assert!((foot[1] - (WINDOW_HEIGHT - row)).abs() <= ROUNDING && (foot[3] - row).abs() <= ROUNDING, "the last {row} points of a window {WINDOW_HEIGHT} high: {foot:?}");
    // What the strip is made of stands in that row, and none of it stands in the bar at the top.
    for name in ["tab-strip", "tab-0", "tab-1", "tab-2", "new-tab", "strip-free"] {
        let at = spot(cx, handle, name);
        assert!(inside(at, foot), "{name} {at:?} is in the row at the foot {foot:?}");
    }
    // The chips in it are the foot's own (26, centred in the row: 8 above and below), not the 30 of the bar's strip.
    let chip = crate::design::top_row().foot.chip;
    for name in ["tab-0", "tab-1", "tab-2"] {
        let at = spot(cx, handle, name);
        assert!((at[3] - chip).abs() <= ROUNDING, "{name} is {chip} high at the foot: {at:?}");
        assert!((at[1] - foot[1] - (row - chip) / 2.0).abs() <= ROUNDING, "{name} has {} above it in the row: {at:?} in {foot:?}", (row - chip) / 2.0);
    }
    let all = all_boxes(cx, handle);
    for (name, at) in all.iter().filter(|(name, _)| name.starts_with("tab-") && name[4..].chars().all(|letter| letter.is_ascii_digit())) {
        assert!(at[1] >= bar, "{name} {at:?} is under the bar's row, not in it");
    }
    // The bar keeps the project chip and its buttons, in its own row.
    for name in ["strip-scope-chip", "palette", "bar-more"] {
        let at = spot(cx, handle, name);
        assert!(at[1] + at[3] <= bar + ROUNDING, "{name} {at:?} stays in the bar's row of {bar}");
    }
    // A script is told where the strip stands, and the strip in the bar's row that never hides says nothing, as every window did before the key.
    let said = cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    assert!(said.starts_with("strip: at the bottom\n"), "{said}");
    // The panes end above the row, with the window's gutter between them, and begin where they began.
    let (top, bottom) = panes_span(cx, &workspace);
    assert!((foot[1] - bottom - GUTTER).abs() <= ROUNDING, "the panes end {GUTTER} above the row: panes end at {bottom}, the row begins at {}", foot[1]);
    // The strip along the top is the same window with the row gone: the panes are the row taller at the foot, the strip is in the bar, and the bar is the strip's own row (46), four points
    // taller than the title row that held no strip, so the panes begin that much lower (they began where the 44 of every bar ended before the places had a height each).
    set_place(cx, &workspace, handle, StripAt::Top, TabsHide::Never);
    assert!(spots(cx, handle, "strip-foot").is_empty(), "no row at the foot with the strip along the top");
    assert!(!cx.update(|cx| workspace.read(cx).describe_sidebar(cx)).contains("strip:"), "and nothing is said of a strip that stands where it always stood");
    let strip = spot(cx, handle, "tab-strip");
    assert!(strip[1] + strip[3] <= strip_row() + ROUNDING, "the strip is in the bar's row of {}: {strip:?}", strip_row());
    let (top_at_top, bottom_at_top) = panes_span(cx, &workspace);
    assert!((bottom_at_top - bottom - row).abs() <= ROUNDING, "the panes are {row} taller without the row at the foot: {bottom_at_top} against {bottom}");
    assert!((top_at_top - top - (strip_row() - bar)).abs() <= ROUNDING, "and begin {} lower, under the taller bar: {top_at_top} against {top}", strip_row() - bar);
    // The chips are the bar's strip's own (30, 8 above and below in the 46).
    let chip = crate::design::top_row().strip.chip;
    let tab = spot(cx, handle, "tab-0");
    assert!((tab[3] - chip).abs() <= ROUNDING && (tab[1] - (strip_row() - chip) / 2.0).abs() <= ROUNDING, "a chip of {chip} in the middle of the bar's row of {}: {tab:?}", strip_row());
    // And back: the window is what it was, box for box.
    set_place(cx, &workspace, handle, StripAt::Bottom, TabsHide::Never);
    assert_eq!(all_boxes(cx, handle), all, "put back at the bottom, every box is where it was");
}

#[gpui_kit::test]
fn the_strip_with_one_tab_and_the_strip_at_the_top_keep_what_they_have(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 1, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Never);
    let foot = spot(cx, handle, "strip-foot");
    assert!(inside(spot(cx, handle, "tab-0"), foot) && inside(spot(cx, handle, "new-tab"), foot), "one tab and the plus stand in the row at the foot");
    assert_eq!(spots(cx, handle, "tab-").keys().filter(|name| name[4..].chars().all(|letter| letter.is_ascii_digit())).count(), 1, "one tab, one chip");
    // A strip along the top (the key as it was before the key was there, `top`) has no row of its own.
    set_place(cx, &workspace, handle, StripAt::Top, TabsHide::Never);
    assert!(spots(cx, handle, "strip-foot").is_empty());
    assert!(spot(cx, handle, "tab-0")[1] + spot(cx, handle, "tab-0")[3] <= strip_row() + ROUNDING, "the tab is in the bar");
}

#[gpui_kit::test]
fn the_list_of_all_tabs_and_the_plus_stand_at_the_foot_and_the_list_opens_all_the_tabs(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 600.0, 14, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Never);
    let foot = spot(cx, handle, "strip-foot");
    for name in ["tab-strip", "tabs-all", "new-tab"] {
        let at = spot(cx, handle, name);
        assert!(inside(at, foot), "{name} {at:?} is in the row at the foot {foot:?} (14 tabs do not fit in 600 points)");
    }
    let listed = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).palette.as_ref().is_some_and(|palette| palette.read(cx).is_tabs()));
    assert!(!listed(cx), "no list of the tabs before");
    press_named(cx, handle, "tabs-all");
    assert!(listed(cx), "the fold at the foot opens the list of all the tabs, as it does at the top");
}

#[gpui_kit::test]
fn a_tab_is_dragged_along_the_strip_at_the_foot_and_dropped_in_a_new_place(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1100.0, 4, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Never);
    assert_eq!(order(cx, &workspace), vec![100, 101, 102, 103]);
    let start = middle_of(cx, handle, "tab-0");
    assert!(start.1 > WINDOW_HEIGHT - foot_row(), "the tab to carry is in the row at the foot: {start:?}");
    press(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1));
    glide(cx, handle, (start.0 + 10.0, start.1));
    let over = middle_of(cx, handle, "tab-2");
    glide(cx, handle, over);
    settle(cx);
    glide(cx, handle, over);
    assert_eq!(spots(cx, handle, "tab-gap").len(), 1, "the gap shows where it would go, in the strip at the foot");
    let gap = spot(cx, handle, "tab-gap");
    assert!(gap[1] >= WINDOW_HEIGHT - foot_row() - ROUNDING, "the gap is in the row at the foot: {gap:?}");
    release(cx, handle, over);
    assert!(spots(cx, handle, "tab-gap").is_empty(), "the gap is gone once the tab is let go");
    assert_eq!(order(cx, &workspace), vec![101, 102, 100, 103], "the tab went to the third place");
}

#[gpui_kit::test]
fn with_the_list_of_vertical_tabs_the_key_changes_nothing(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Vertical, StripAt::Top, TabsHide::Never);
    let at_the_top = all_boxes(cx, handle);
    let span = panes_span(cx, &workspace);
    assert!(!at_the_top.contains_key("strip-foot") && !at_the_top.contains_key("tab-strip"), "the list has no strip and no row at the foot");
    set_place(cx, &workspace, handle, StripAt::Bottom, TabsHide::Never);
    assert_eq!(all_boxes(cx, handle), at_the_top, "`strip_at = bottom` with the list: every box is where it was");
    assert_eq!(panes_span(cx, &workspace), span, "and the panes too");
    let said = cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    assert!(!said.contains("strip:"), "and a script is told nothing of a strip: {said}");
}

#[gpui_kit::test]
fn a_notice_stands_over_the_strip_at_the_foot_and_not_under_it(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Never);
    edit(cx, &workspace, |ws, cx| ws.tell("Worktree removed".to_string(), cx));
    frames(cx, handle);
    let foot = spot(cx, handle, "strip-foot");
    let notice = spot(cx, handle, "window-notice");
    assert!(notice[1] + notice[3] <= foot[1] + ROUNDING, "the line stands over the row, not under it: {notice:?} over {foot:?}");
    // The same line with the strip along the top stands over the foot of the window, as it always did, and the row's height lower.
    set_place(cx, &workspace, handle, StripAt::Top, TabsHide::Never);
    let top = spot(cx, handle, "window-notice");
    assert!((top[1] - notice[1] - foot_row()).abs() <= ROUNDING, "it stands {} lower with no row at the foot: {top:?} against {notice:?}", foot_row());
}

#[gpui_kit::test]
fn a_window_of_480_points_or_less_is_laid_out_with_the_row_at_the_foot_too(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Never);
    resize_to(cx, handle, 420.0);
    frames(cx, handle);
    let foot = spot(cx, handle, "strip-foot");
    assert!((foot[2] - 420.0).abs() <= ROUNDING && (foot[1] - (WINDOW_HEIGHT - foot_row())).abs() <= ROUNDING, "{foot:?}");
    let (_, bottom) = panes_span(cx, &workspace);
    assert!(bottom <= foot[1] - GUTTER + ROUNDING, "the panes end above the row in a narrow window: {bottom} against {foot:?}");
}
