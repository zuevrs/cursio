//! The bar at the window's foot (`strip_at = "bottom"`, his A1039f: «у них можно даже снизу табы показывать»; his A1163a: «почему когда я выбрал отображение снизу - ушли только табы а не вся шапка?»), in windows of
//! GPUI's test platform with stand-in panes (tab N, counting from 0, holds the pane numbered 100 + N). With `tabs = "horizontal"` the WHOLE bar is the LAST row of the window, under the panes: the project,
//! the tabs with the plus and the list of all tabs that stands for the folded ones, the search and the menu, and the top keeps the room of the window's buttons in the head of the first pane and nothing else; the
//! drag of a tab works at the foot as it does at the top; a bar along the top is as it was; and with the list of the vertical tabs the key changes nothing. What hides the bar (`tabs_hide = "auto"`) is
//! `strip_hide_tests.rs`.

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

/// What the bar is made of that a window of these tests draws: the project's chip, the strip with its tabs, its plus and its free end, the search and the menu.
const THE_BAR: [&str; 9] = ["strip-scope-chip", "tab-strip", "tab-0", "tab-1", "tab-2", "new-tab", "strip-free", "palette", "bar-more"];

#[gpui_kit::test]
fn the_whole_bar_at_the_bottom_is_the_last_row_of_the_window_and_the_top_keeps_the_room_of_the_windows_buttons_only(cx: &mut TestAppContext) {
    // MENDED to the new fact (his A1163a, rule 8): this was `the_strip_at_the_bottom_is_the_last_row_of_the_window_under_the_panes_and_the_bar_keeps_its_own`, and it pinned the bar keeping the project's
    // chip, the search and the menu at the top while only the tabs went to the foot: a second bar. The whole bar is the one row at the foot now, and nothing of it is at the top.
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Never);
    let row = foot_row();
    let foot = spot(cx, handle, "strip-foot");
    // The window is 700 high: the row is the last `foot_row()` of it, as wide as the window.
    assert!((foot[0]).abs() <= ROUNDING && (foot[2] - 1000.0).abs() <= ROUNDING, "as wide as the window: {foot:?}");
    assert!((foot[1] - (WINDOW_HEIGHT - row)).abs() <= ROUNDING && (foot[3] - row).abs() <= ROUNDING, "the last {row} points of a window {WINDOW_HEIGHT} high: {foot:?}");
    // Everything the bar is made of stands in that row, and so does whatever else of it is drawn: nothing of it is left at the top.
    for name in THE_BAR {
        let at = spot(cx, handle, name);
        assert!(inside(at, foot), "{name} {at:?} is in the row at the foot {foot:?}");
    }
    let all = all_boxes(cx, handle);
    for name in ["sessions", "bar-board", "bar-activity", "files", "tabs-all"] {
        if let Some(at) = all.get(name) {
            assert!(inside(*at, foot), "{name} {at:?} is in the row at the foot {foot:?} or is not drawn");
        }
    }
    // The chips in it are the row's one thickness, centred in the row; it is the chip of the bar's strip (`design::top_row`: the foot is the bar along the top turned over, his A1176b and A1336).
    let chip = crate::design::top_row().strip.capsule;
    for name in ["tab-0", "tab-1", "tab-2"] {
        let at = spot(cx, handle, name);
        assert!((at[3] - chip).abs() <= ROUNDING, "{name} is {chip} high at the foot: {at:?}");
        assert!((at[1] - foot[1] - (row - chip) / 2.0).abs() <= ROUNDING, "{name} has {} above it in the row: {at:?} in {foot:?}", (row - chip) / 2.0);
    }
    // The pieces stand in the order of the bar: the project's chip before the tabs, the free end after them, the search and the menu at the right end.
    let order = ["strip-scope-chip", "tab-0", "tab-1", "tab-2", "strip-free", "palette", "bar-more"];
    let lefts: Vec<f32> = order.iter().map(|name| spot(cx, handle, name)[0]).collect();
    assert!(lefts.windows(2).all(|pair| pair[0] <= pair[1] + ROUNDING), "the bar's pieces stand in their order along the row: {lefts:?}");
    // A script is told where the bar stands, and the bar that never hides says only that.
    let said = cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    assert!(said.starts_with("strip: at the bottom\n"), "{said}");
    // The top is the one row that a window with no bar over its cards has: the panes begin at the gutter and end above the row, with the gutter between them and it.
    let (top, bottom) = panes_span(cx, &workspace);
    assert!((top - GUTTER).abs() <= ROUNDING, "the panes begin at the window's gutter: {top}");
    assert!((foot[1] - bottom - GUTTER).abs() <= ROUNDING, "the panes end {GUTTER} above the row: panes end at {bottom}, the row begins at {}", foot[1]);
    // The head of the first pane wears the room of the window's buttons and nothing else: no door of the list, no plus, no menu of the window and no door to Files and Changes (the bar at the foot holds them).
    let (first, corner, buttons, carries) = read(cx, &workspace, |ws| {
        let first = ws.layout.panes.first().map(|(id, _)| *id).expect("a pane is laid out");
        (first, ws.corner_of_pane(first), ws.corner_button_count(), ws.carries_window_lines(first))
    });
    let corner = corner.unwrap_or_else(|| panic!("the head of pane {first} wears the corner"));
    assert!(corner.lights && corner.pad > 0.0, "the room of the window's buttons: {corner:?}");
    assert_eq!(buttons, 0, "and no button of its own");
    assert!(!carries, "and no line of the window's menu: the bar at the foot has it");
    let drag = spot(cx, handle, "one-row-drag");
    let head_row = [0.0, 0.0, 1000.0, GUTTER + crate::design::pane_head().height + 1.0];
    assert!(inside(drag, head_row) && drag[2] > 0.0, "the room of the window's buttons is a place to take the window by, in the top row {head_row:?}: {drag:?}");
    // The bar along the top is the same window with the row gone: the panes are the row taller than at the foot, the bar is in the row at the top, and the cards begin under it (the strip's own row, 46,
    // taller than the title row that held no strip).
    set_place(cx, &workspace, handle, StripAt::Top, TabsHide::Never);
    assert!(spots(cx, handle, "strip-foot").is_empty(), "no row at the foot with the bar along the top");
    assert!(!cx.update(|cx| workspace.read(cx).describe_sidebar(cx)).contains("strip:"), "and nothing is said of a bar that stands where it always stood");
    for name in THE_BAR {
        let at = spot(cx, handle, name);
        assert!(at[1] + at[3] <= strip_row() + ROUNDING, "{name} {at:?} is in the bar's row of {} along the top", strip_row());
    }
    let (top_at_top, bottom_at_top) = panes_span(cx, &workspace);
    assert!((bottom_at_top - bottom - row).abs() <= ROUNDING, "the panes are {row} taller without the row at the foot: {bottom_at_top} against {bottom}");
    assert!((top_at_top - top - (strip_row() - GUTTER)).abs() <= ROUNDING, "and begin {} lower, under the bar: {top_at_top} against {top}", strip_row() - GUTTER);
    // The chips are the bar's strip's own, the row's one thickness, with the same room above and below them.
    let chip = crate::design::top_row().strip.capsule;
    let tab = spot(cx, handle, "tab-0");
    assert!((tab[3] - chip).abs() <= ROUNDING && (tab[1] - (strip_row() - chip) / 2.0).abs() <= ROUNDING, "a chip of {chip} in the middle of the bar's row of {}: {tab:?}", strip_row());
    // And back: the window is what it was, box for box.
    set_place(cx, &workspace, handle, StripAt::Bottom, TabsHide::Never);
    assert_eq!(all_boxes(cx, handle), all, "put back at the bottom, every box is where it was");
}

#[gpui_kit::test]
fn the_bar_is_drawn_at_one_edge_only_whichever_edge_the_key_names(cx: &mut TestAppContext) {
    // The one answer (`bar_at_foot`) is what the bar, the cards' room and the window's buttons all follow: at each edge the bar's pieces are in its row and not one is in the other.
    for (at, rows) in [(StripAt::Top, (0.0, strip_row())), (StripAt::Bottom, (WINDOW_HEIGHT - foot_row(), WINDOW_HEIGHT))] {
        let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, at, TabsHide::Never);
        let all = all_boxes(cx, handle);
        for name in THE_BAR {
            let at_edge = *all.get(name).unwrap_or_else(|| panic!("{at:?}: {name} is drawn; what is: {:?}", all.keys().collect::<Vec<_>>()));
            assert!(at_edge[1] >= rows.0 - ROUNDING && at_edge[1] + at_edge[3] <= rows.1 + ROUNDING, "{at:?}: {name} {at_edge:?} is in the row {rows:?}");
            // One box of each name: a bar made twice would leave two of a kind, and the second would be the one that a script finds.
            assert_eq!(spots(cx, handle, name).keys().filter(|key| key.as_str() == name).count(), 1, "{at:?}: {name} is drawn once");
        }
        assert_eq!(read(cx, &workspace, |ws| ws.bar_at_foot()), at == StripAt::Bottom);
        // The room the cards give up: the row at the foot, or the bar's row at the top, which is where the first head begins.
        let (top, bottom) = panes_span(cx, &workspace);
        let (begin, end) = if at == StripAt::Bottom { (GUTTER, WINDOW_HEIGHT - foot_row() - GUTTER) } else { (strip_row(), WINDOW_HEIGHT - GUTTER) };
        assert!((top - begin).abs() <= ROUNDING && (bottom - end).abs() <= ROUNDING, "{at:?}: the panes span {top}..{bottom}, not {begin}..{end}");
    }
}

#[gpui_kit::test]
fn a_menu_of_the_bar_rises_from_its_button_at_the_foot_and_hangs_under_it_along_the_top(cx: &mut TestAppContext) {
    for at in [StripAt::Bottom, StripAt::Top] {
        let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, at, TabsHide::Never);
        let more = middle_of(cx, handle, "bar-more");
        cx.update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| ws.open_more_menu(point(gpui_kit::px(more.0), gpui_kit::px(more.1)), window, cx));
            window.render_frame(cx);
        })
        .expect("the window is open");
        let (menu_at, rises, rise) = read(cx, &workspace, |ws| {
            let menu = ws.sidebar.menu.as_ref().expect("the menu is open");
            (menu.at, menu.rises, ws.menu_rises_from())
        });
        if at == StripAt::Bottom {
            assert_eq!(rises, Some(gpui_kit::Anchor::BottomLeft), "its lower left corner stands at the place");
            let rise = rise.expect("a bar at the foot says how far its menus rise");
            assert!((menu_at.1 - (WINDOW_HEIGHT - rise)).abs() <= ROUNDING, "two points over the button, in the row at the foot: {menu_at:?}");
            assert!(menu_at.1 > WINDOW_HEIGHT - foot_row() - 12.0, "over the row and not far from it: {menu_at:?}");
        } else {
            assert_eq!(rises, None, "a menu of a bar along the top hangs from its place");
            assert!(menu_at.1 < strip_row() + 12.0, "under the bar's button: {menu_at:?}");
            assert_eq!(read(cx, &workspace, |ws| ws.card_rises_from()), None);
        }
    }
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

/// Where the probed pieces of a card begin and end, from the window's top: every named box of the last frame whose name starts with `prefix`.
fn card_span(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> (f32, f32) {
    let pieces: Vec<[f32; 4]> = all_boxes(cx, handle).into_iter().filter(|(name, _)| name.starts_with(prefix)).map(|(_, rect)| rect).collect();
    assert!(!pieces.is_empty(), "no box called {prefix}... is drawn");
    (pieces.iter().map(|rect| rect[1]).fold(f32::MAX, f32::min), pieces.iter().map(|rect| rect[1] + rect[3]).fold(f32::MIN, f32::max))
}

/// How a card stands against the bar it was opened from: along the top it begins under the bar's row, in the upper half of the window, and where the whole bar stands at the foot it ends just over the bar's row
/// (the card is as tall as its rows, so it is the end that says which bar it hangs from, not the middle of the window).
fn hangs_from_the_bar(at: StripAt, span: (f32, f32), bar: f32, foot: f32, what: &str) {
    match at {
        StripAt::Top => assert!(span.0 >= bar - 4.0 - ROUNDING && span.0 < WINDOW_HEIGHT / 2.0, "{what}: along the top it hangs under the bar's row ({bar} high): {span:?}"),
        StripAt::Bottom => assert!(span.1 <= WINDOW_HEIGHT - foot + ROUNDING && span.1 > WINDOW_HEIGHT - foot - 60.0, "{what}: at the foot it rises from the bar's row ({foot} high): {span:?}"),
    }
}

/// The card that marks a tab (its mark, its colour, its name) is one of the cards that hang from the bar: it hangs under the bar along the top and RISES from the whole bar where that stands at the foot,
/// over the tab it was asked for (his A1163a: it came out at the top of the window, a window's height away from its tab).
#[gpui_kit::test]
fn the_card_that_marks_a_tab_rises_from_the_bar_at_the_foot_and_hangs_under_the_bar_along_the_top(cx: &mut TestAppContext) {
    for at in [StripAt::Top, StripAt::Bottom] {
        let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, at, TabsHide::Never);
        let (bar, tab) = (read(cx, &workspace, |ws| ws.bar_height()), spot(cx, handle, "tab-1"));
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_mark_menu(101, tab[0], window, cx))).expect("the window is open");
        frames(cx, handle);
        hangs_from_the_bar(at, card_span(cx, handle, "mark-"), bar, foot_row(), "the card that marks a tab");
    }
}

/// The glance at the automations, which the bar's menu opens, stands as the other cards of the bar do: under it along the top, rising from it at the foot, whatever its height is (the card is as tall as its rows).
#[gpui_kit::test]
fn the_glance_at_the_automations_rises_from_the_bar_at_the_foot_and_hangs_under_the_bar_along_the_top(cx: &mut TestAppContext) {
    for at in [StripAt::Top, StripAt::Bottom] {
        let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, at, TabsHide::Never);
        let bar = read(cx, &workspace, |ws| ws.bar_height());
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_glance(window, cx))).expect("the window is open");
        frames(cx, handle);
        hangs_from_the_bar(at, card_span(cx, handle, "schedules-pop-"), bar, foot_row(), "the glance at the automations");
    }
}
