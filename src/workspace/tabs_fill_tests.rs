//! The strip that fills (`tabs_fill`, `build117` t4): what the switch changes in a window (the tabs that fit stand at one width, the plus follows
//! the last, every tab keeps its x), what it leaves (off, nothing moves; tabs that do not fit are in the strip's own cells; the vertical list has
//! no strip), and the hostile cases (one tab, a window made wider and narrower while a tab is carried, a name being typed). The width as a number
//! is `tabs/fill_tests.rs`. A window of GPUI's test platform with stand-in panes.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{drawn, spots, window};
use super::*;
use crate::config::TabsLayout;
use crate::tabs;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};
use std::collections::BTreeMap;
use std::time::Duration;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9500;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with `count` tabs (the first in front), the layout and the switch as asked, drawn until the strip has measured
/// its room and used it.
fn open(cx: &mut TestAppContext, fill: bool, count: PaneId, width: f32, layout: TabsLayout) -> Scene {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for n in 0..count {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = layout;
        ws.config.tabs_fill = fill;
        ws
    });
    resize(cx, handle, width);
    (guard, handle, view)
}

fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// Time passes past every glide of the window, and the frames that measure the strip and use what they measured are drawn.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..3 {
        spots(cx, handle, "tab-strip");
    }
}

fn spot(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> [f32; 4] {
    let all = spots(cx, handle, name);
    *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()))
}

/// The chips of the strip by their tab's place: the left edge and the width of each.
fn chips(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<usize, (f32, f32)> {
    spots(cx, handle, "tab-")
        .into_iter()
        .filter_map(|(name, [x, _, w, _])| Some((name.strip_prefix("tab-")?.parse().ok()?, (x, w))))
        .collect()
}

/// The room that the strip has, as the bar measures it: the strip and what is free after the plus.
fn room(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    spot(cx, handle, "tab-strip")[2] + spot(cx, handle, "strip-free")[2]
}

fn set_fill(cx: &mut TestAppContext, view: &Entity<Workspace>, handle: AnyWindowHandle, on: bool) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.config.tabs_fill = on;
            cx.notify();
        })
    });
    settle(cx, handle);
}

#[gpui_kit::test]
fn with_the_switch_off_a_tab_is_as_wide_as_its_name_needs_whatever_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx, false, 3, 1000.0, TabsLayout::Horizontal);
    let narrow = chips(cx, handle);
    resize(cx, handle, 1500.0);
    let wide = chips(cx, handle);
    assert_eq!(narrow.len(), 3, "three chips: {narrow:?}");
    for (ix, (_, width)) in &narrow {
        assert!(*width < tabs::FILL_MOST - 20.0, "tab {ix} is {width} points wide with the switch off: stretched without being asked");
        assert!((width - wide[ix].1).abs() <= 0.5, "tab {ix} is {width} wide in 1000 points and {} in 1500", wide[ix].1);
    }
}

#[gpui_kit::test]
fn with_the_switch_on_few_tabs_stand_at_the_most_one_gap_apart_and_the_plus_follows_the_last_and_every_tab_keeps_its_x(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx, true, 3, 1200.0, TabsLayout::Horizontal);
    let at = chips(cx, handle);
    assert_eq!(at.len(), 3, "{at:?}");
    for (ix, (_, width)) in &at {
        assert!((width - tabs::FILL_MOST).abs() <= 1.0, "tab {ix} is {width} points wide, not the most ({})", tabs::FILL_MOST);
    }
    for ix in 0..2 {
        let ((x, width), (next, _)) = (at[&ix], at[&(ix + 1)]);
        assert!((next - (x + width) - tabs::GAP).abs() <= 1.0, "tabs {ix} and {} are not one gap apart: {x} {width} {next}", ix + 1);
    }
    let plus = spot(cx, handle, "new-tab");
    let (last, width) = at[&2];
    assert!(plus[0] >= last + width - 0.5, "the plus does not stand on the last tab: {plus:?} after {last} {width}");
    assert!(plus[0] <= last + width + 24.0, "the plus follows the last tab: {plus:?} after {last} {width}");
    let closes = drawn(cx, handle, "tab-close-");
    assert_eq!(closes, vec!["tab-close-0", "tab-close-1", "tab-close-2"], "every tab keeps its close button");
}

#[gpui_kit::test]
fn tabs_that_fit_share_the_room_at_one_width_and_leave_the_kept_room_free(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx, true, 4, 1100.0, TabsLayout::Horizontal);
    let room = room(cx, handle);
    let each = tabs::fill_width(room, 4).unwrap_or_else(|| panic!("four tabs fit in {room} points: this window is too narrow for the test"));
    assert!(each < tabs::FILL_MOST, "{room} points are too wide to tell a share from the most: {each}");
    let at = chips(cx, handle);
    for (ix, (_, width)) in &at {
        assert!((width - each).abs() <= 0.6, "tab {ix} is {width} points wide, a share of {room} is {each}");
    }
    let (strip, free) = (spot(cx, handle, "tab-strip"), spot(cx, handle, "strip-free"));
    assert!((strip[2] - (4.0 * each + 3.0 * tabs::GAP)).abs() <= 1.0, "the tabs and the gaps are the strip: {strip:?}");
    assert!(free[2] >= tabs::FILL_KEEPS - 0.5 && free[2] < tabs::FILL_KEEPS + 6.0, "the free room is what is kept and the points that do not share: {free:?}");
    let last = at[&3];
    assert!(last.0 + last.1 <= strip[0] + strip[2] + 1.0, "the last tab is inside the strip: {last:?} {strip:?}");
}

#[gpui_kit::test]
fn a_single_tab_is_as_wide_as_the_most_and_does_not_move_the_plus_out_of_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, 1, 1000.0, TabsLayout::Horizontal);
    let at = chips(cx, handle);
    assert_eq!(at.len(), 1, "{at:?}");
    assert!((at[&0].1 - tabs::FILL_MOST).abs() <= 1.0, "{:?}", at[&0]);
    let plus = spot(cx, handle, "new-tab");
    assert!(plus[0] > at[&0].0 + at[&0].1 - 0.5 && plus[0] + plus[2] < 1000.0, "the plus follows the tab and is in the window: {plus:?}");
    set_fill(cx, &view, handle, false);
    let off = chips(cx, handle);
    assert!(off[&0].1 < tabs::FILL_MOST - 20.0, "turned off, the tab is as wide as its name needs again: {:?}", off[&0]);
}

#[gpui_kit::test]
fn tabs_that_do_not_fit_are_in_the_strips_own_cells_with_the_switch_on_or_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, false, 40, 1000.0, TabsLayout::Horizontal);
    let off = chips(cx, handle);
    assert!(!off.is_empty(), "the strip draws chips");
    set_fill(cx, &view, handle, true);
    let on = chips(cx, handle);
    assert_eq!(on.keys().collect::<Vec<_>>(), off.keys().collect::<Vec<_>>(), "the same chips are drawn");
    for (ix, (x, width)) in &off {
        let (x2, width2) = on[ix];
        assert!((x - x2).abs() <= 0.5 && (width - width2).abs() <= 0.5, "tab {ix} is at {x} {width} with the switch off and {x2} {width2} with it on");
    }
}

#[gpui_kit::test]
fn the_chips_are_all_of_one_width_at_every_size_of_the_window_and_inside_the_strip_where_they_fit(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx, true, 4, 1600.0, TabsLayout::Horizontal);
    let mut filled = 0;
    for width in [1600.0, 1100.0, 800.0, 640.0, 520.0, 400.0, 300.0, 1400.0, 1000.0] {
        resize(cx, handle, width);
        let at = chips(cx, handle);
        if at.len() < 2 {
            continue;
        }
        let widths: Vec<f32> = at.values().map(|(_, width)| *width).collect();
        let (least, most) = (widths.iter().cloned().fold(f32::MAX, f32::min), widths.iter().cloned().fold(0.0, f32::max));
        assert!(most - least <= 1.0, "at {width} points the chips are {widths:?}");
        let room = room(cx, handle);
        if let Some(each) = tabs::fill_width(room, 4) {
            filled += 1;
            assert!((least - each).abs() <= 0.6, "at {width} points the chips are {least} wide and a share of {room} is {each}");
            let strip = spot(cx, handle, "tab-strip");
            let last = at[&3];
            assert!(last.0 + last.1 <= strip[0] + strip[2] + 1.0, "at {width} points the last tab is outside the strip: {last:?} {strip:?}");
            let plus = spot(cx, handle, "new-tab");
            assert!(plus[0] >= last.0 + last.1 - 0.5, "at {width} points the plus stands on the last tab: {plus:?} {last:?}");
        }
    }
    assert!(filled >= 3, "the sizes have to include some where the tabs are filled: {filled}");
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to the place with the button down, and a frame is drawn there.
fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseMoveEvent { position: point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseUpEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

fn middle_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    let [x, y, w, h] = spot(cx, handle, name);
    (x + w / 2.0, y + h / 2.0)
}

#[gpui_kit::test]
fn the_gap_of_a_carried_tab_follows_the_width_of_the_others_while_the_window_is_made_wider_and_narrower(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, 4, 1100.0, TabsLayout::Horizontal);
    let start = middle_of(cx, handle, "tab-0");
    press(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1));
    glide(cx, handle, (start.0 + 10.0, start.1));
    let over = middle_of(cx, handle, "tab-2");
    glide(cx, handle, over);
    settle(cx, handle);
    glide(cx, handle, over);
    let lifted = spot(cx, handle, "tab-gap")[2];
    let mut followed = 0;
    for width in [1500.0, 1100.0, 1300.0, 1600.0] {
        resize(cx, handle, width);
        let over = middle_of(cx, handle, "tab-2");
        glide(cx, handle, over);
        settle(cx, handle);
        glide(cx, handle, over);
        let gap = spot(cx, handle, "tab-gap")[2];
        let room = room(cx, handle);
        let each = tabs::fill_width(room, 4).expect("four tabs fit at these sizes");
        assert!((gap - each).abs() <= 1.0, "at {width} points the gap is {gap} wide, the others are {each} (it was {lifted} when the tab was lifted)");
        let others: Vec<f32> = chips(cx, handle).into_iter().filter(|(ix, _)| *ix != 0).map(|(_, (_, w))| w).collect();
        assert!(others.iter().all(|w| (w - each).abs() <= 1.0), "at {width} points the other chips are {others:?}, a share is {each}");
        if (gap - lifted).abs() > 5.0 {
            followed += 1;
        }
    }
    assert!(followed >= 1, "the sizes have to include one where the share is not what it was when the tab was lifted ({lifted})");
    let drop_at = middle_of(cx, handle, "tab-2");
    release(cx, handle, drop_at);
    assert!(drawn(cx, handle, "tab-gap").is_empty(), "the gap is gone once the tab is let go");
    let order: Vec<PaneId> = cx.update(|cx| view.read(cx).tabs.iter().flat_map(|tab| tab.root.leaves()).collect());
    assert_eq!(order, vec![FIRST + 1, FIRST + 2, FIRST, FIRST + 3], "the tab went to the third place");
}

#[gpui_kit::test]
fn a_tab_being_renamed_keeps_its_room_and_the_others_share_what_is_left_without_pushing_anything_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, 4, 1500.0, TabsLayout::Horizontal);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.start_rename(1, window, cx))).expect("the window is open");
    settle(cx, handle);
    let at = chips(cx, handle);
    let (_, renamed) = at[&1];
    assert!((200.0 - 1.0..=260.0 + 1.0).contains(&renamed), "the chip of the name that is typed is between its least and its most: {renamed}");
    let room = room(cx, handle);
    let others = tabs::fill_width(room - 260.0 - tabs::GAP, 3).expect("three tabs fit beside a name");
    for ix in [0, 2, 3] {
        assert!((at[&ix].1 - others).abs() <= 1.0, "tab {ix} is {} wide, the share beside a name is {others}", at[&ix].1);
    }
    let (strip, last) = (spot(cx, handle, "tab-strip"), at[&3]);
    assert!(last.0 + last.1 <= strip[0] + strip[2] + 1.0, "the last tab is inside the strip: {last:?} {strip:?}");
    assert!(drawn(cx, handle, "tabs-all").is_empty(), "nothing is pushed out of the strip, so the list of all tabs does not appear");
}

#[gpui_kit::test]
fn the_vertical_list_has_no_strip_and_is_the_same_with_the_switch_on_or_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, false, 5, 1000.0, TabsLayout::Vertical);
    assert!(drawn(cx, handle, "tab-strip").is_empty(), "the vertical layout has no strip");
    let off = spots(cx, handle, "side-tab-");
    assert_eq!(off.len(), 5, "five rows: {:?}", off.keys().collect::<Vec<_>>());
    set_fill(cx, &view, handle, true);
    assert!(drawn(cx, handle, "tab-strip").is_empty(), "and still none with the switch on");
    assert_eq!(spots(cx, handle, "side-tab-"), off, "the rows are where they were");
}
