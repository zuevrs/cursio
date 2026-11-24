//! Autobalance in a window (`autobalance.rs`, item t1 of `build107_rex_p1a_panes_focus_and_fade`): the shares that panes have after a pane opens or
//! closes with the setting on and off, that a size a divider was dragged to is kept through a change of focus and through a pane that opens or closes
//! (b3441: it goes only with Equalize panes), and that a pane that closes while a divider is held does not leave the drag on a split that has changed.
//! GPUI's test window; the panes are stand-ins that the server does not know (nothing is spawned). The divider is held and moved by the pointer's
//! own events, and a split and a close go where the key, the menu and the palette go (`Workspace::split`, `request_close_pane`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click_at, spots, window};
use super::*;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};
use gpui_kit::test::TestWindowExt as _;

/// The panes of the tests. Their numbers are far from the small ones that a new pane is given by the test server, which a stand-in pane must not share.
const A: PaneId = 101;
const B: PaneId = 102;
const C: PaneId = 103;

/// The most that the widths of `n` panes in a row that are even may differ: every split takes the gap between its two sides from the room of the panes
/// after it, so each pane is a gap's share (the gap over the panes still to come) narrower than the one before it; those add up to this, and a point for the
/// arithmetic of the windows. It is under two hundredths of a row, where a split at a half leaves the first of three panes twice as wide as the others.
fn even_to(n: usize) -> f32 {
    GAP * (2..n).map(|j| 1.0 / j as f32).sum::<f32>() + 1.0
}

/// A tab of the panes `ids` side by side with autobalance `on` or off, and a frame drawn, so that the window knows the layout it begins with.
fn open(cx: &mut TestAppContext, on: bool, ids: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.autobalance_panes = on;
        tab_of(&mut ws, ids, "even", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    (guard, handle, view)
}

/// The key, the menu and the palette all come to `Workspace::split`. The panes that it makes are not known to the test server, and are told so.
fn split(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, axis: Axis) -> PaneId {
    let new = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |ws, cx| {
                ws.split(axis, window, cx);
                for id in ws.tabs[ws.active].root.leaves() {
                    ws.session.unregister(id);
                }
                ws.tabs[ws.active].focused
            })
        })
        .expect("the window is open");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    new
}

fn close(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.request_close_pane(pane, false, window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The widths of the panes of the tab in front, from the first to the last, as the window laid them out.
fn widths(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<f32> {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].root.leaves().iter().map(|id| ws.layout.rect_of(*id).expect("the pane is laid out").w).collect()
    })
}

fn spread(sizes: &[f32]) -> f32 {
    sizes.iter().cloned().fold(f32::MIN, f32::max) - sizes.iter().cloned().fold(f32::MAX, f32::min)
}

/// Where the first divider is, in the window's own points: its middle.
fn divider(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (f32, f32) {
    cx.update(|cx| {
        let rect = view.read(cx).layout.dividers.first().expect("the tab has a divider").rect;
        (f32::from(crate::scale::px(rect.x + rect.w / 2.0)), f32::from(crate::scale::px(rect.y + rect.h / 2.0)))
    })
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
fn drag_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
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
}

/// A click on the head of the pane `id`, which is where a person gives a pane the keyboard with the pointer (a stand-in pane has no terminal to take a
/// click in its body).
fn click_head(cx: &mut TestAppContext, handle: AnyWindowHandle, id: PaneId) {
    let heads = spots(cx, handle, "pane-head-");
    let head = *heads.get(&format!("pane-head-{id}")).unwrap_or_else(|| panic!("the head of the pane {id} is drawn"));
    click_at(cx, handle, head[0] + 3.0, head[1] + head[3] / 2.0);
}

fn focused(cx: &mut TestAppContext, view: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].focused
    })
}

#[gpui_kit::test]
fn with_autobalance_on_each_pane_that_opens_leaves_all_of_them_the_same_width(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[A]);
    split(cx, handle, &view, Axis::Columns);
    split(cx, handle, &view, Axis::Columns);
    let sizes = widths(cx, &view);
    assert_eq!(sizes.len(), 3);
    assert!(spread(&sizes) <= even_to(sizes.len()), "three panes after two splits are a third each: {sizes:?}");
    split(cx, handle, &view, Axis::Columns);
    let sizes = widths(cx, &view);
    assert!(sizes.len() == 4 && spread(&sizes) <= even_to(sizes.len()), "and four panes are a quarter each: {sizes:?}");
}

#[gpui_kit::test]
fn with_autobalance_off_the_shares_are_what_a_split_always_gave(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, false, &[A]);
    split(cx, handle, &view, Axis::Columns);
    split(cx, handle, &view, Axis::Columns);
    let sizes = widths(cx, &view);
    assert!(sizes[0] > 1.9 * sizes[1] && (sizes[1] - sizes[2]).abs() <= even_to(2), "the pane that was split gives half of its half: {sizes:?}");
}

#[gpui_kit::test]
fn a_pane_that_closes_gives_the_others_even_shares(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[A, B, C]);
    // The tab was made as a row whose shares are a half and two quarters; nothing has opened or closed in it yet.
    let before = widths(cx, &view);
    assert!(before[0] > 1.9 * before[1], "a layout that comes is the person's: {before:?}");
    close(cx, handle, &view, B);
    let sizes = widths(cx, &view);
    assert!(sizes.len() == 2 && spread(&sizes) <= even_to(sizes.len()), "two panes are half each: {sizes:?}");
}

// b3441 mends the pin of the old test of this name (`..._and_goes_with_the_next_close`), which said that the next pane to close evens a divider that was dragged:
// the divider that a hand placed now stays through it, and Equalize panes is what lets it go.
#[gpui_kit::test]
fn a_size_that_was_dragged_is_kept_through_a_change_of_focus_and_a_pane_that_closes_and_goes_with_equalize(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[A]);
    split(cx, handle, &view, Axis::Columns);
    split(cx, handle, &view, Axis::Columns);
    // A pane that came in is whole when its spring is over, about half a second on: a click on its head before that lands on the edge that its box cuts (b3449).
    let spring = std::time::Duration::from_millis(1000);
    cx.executor().advance_clock(spring);
    crate::widgets::advance_clock(spring);
    cx.run_until_parked();
    // The first divider is taken a good way to the right with the pointer's own events.
    let from = divider(cx, &view);
    press(cx, handle, from);
    drag_to(cx, handle, (from.0 + 120.0, from.1));
    release(cx, handle, (from.0 + 120.0, from.1));
    let dragged = widths(cx, &view);
    assert!(dragged[0] > dragged[1] + 40.0 && dragged[0] > dragged[2] + 40.0, "the first pane is the widest after the drag: {dragged:?}");
    // The keyboard goes to another pane, by a click in it, and then to the first by a click in that.
    let pane = cx.update(|cx| view.read(cx).tabs[0].root.leaves()[1]);
    click_head(cx, handle, pane);
    assert_eq!(focused(cx, &view), pane, "the click gave it the keyboard");
    let first = cx.update(|cx| view.read(cx).tabs[0].root.leaves()[0]);
    click_head(cx, handle, first);
    assert_eq!(focused(cx, &view), first);
    assert_eq!(widths(cx, &view), dragged, "a change of focus does not undo the size that was dragged");
    // A pane that closes does not either: the first divider is the one that was dragged, and it stays where it was put.
    close(cx, handle, &view, pane);
    let sizes = widths(cx, &view);
    assert_eq!(sizes.len(), 2);
    assert_eq!(sizes[0], dragged[0], "the first pane is as wide as the hand left it: {sizes:?} after {dragged:?}");
    // Equalize panes is what lets it go.
    let equalize = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::EqualizePanes, window, cx))).expect("the window is open");
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    };
    equalize(cx);
    let sizes = widths(cx, &view);
    assert!(spread(&sizes) <= even_to(sizes.len()), "the two panes are even again: {sizes:?}");
}

#[gpui_kit::test]
fn a_pane_that_opens_leaves_a_dragged_divider_where_it_was_and_evens_the_panes_beside_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[A]);
    split(cx, handle, &view, Axis::Columns);
    split(cx, handle, &view, Axis::Columns);
    let from = divider(cx, &view);
    press(cx, handle, from);
    drag_to(cx, handle, (from.0 + 120.0, from.1));
    release(cx, handle, (from.0 + 120.0, from.1));
    let dragged = widths(cx, &view);
    // A fourth pane opens, beside the last one: it does not take the dragged divider with it.
    split(cx, handle, &view, Axis::Columns);
    let sizes = widths(cx, &view);
    assert_eq!(sizes.len(), 4);
    assert_eq!(sizes[0], dragged[0], "the first pane stays as wide as the hand made it: {sizes:?} after {dragged:?}");
    // The three that are on the other side of it are even among themselves, with a point for each of the splits that rounds its share.
    assert!(spread(&sizes[1..]) <= even_to(3) + 1.0, "the other three are a third each of what is left: {sizes:?}");
}

#[gpui_kit::test]
fn a_pane_that_closes_while_a_divider_is_held_lets_the_drag_go_and_leaves_the_others_even(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[A]);
    split(cx, handle, &view, Axis::Columns);
    split(cx, handle, &view, Axis::Columns);
    let from = divider(cx, &view);
    press(cx, handle, from);
    assert!(cx.update(|cx| view.read(cx).drag.is_some()), "the divider is held");
    let last = cx.update(|cx| view.read(cx).tabs[0].root.leaves()[2]);
    close(cx, handle, &view, last);
    assert!(cx.update(|cx| view.read(cx).drag.is_none()), "the tree changed under the pointer, so the drag is let go");
    // The pointer goes on moving with the button down: nothing is dragged, and nothing is lost.
    drag_to(cx, handle, (from.0 + 200.0, from.1));
    release(cx, handle, (from.0 + 200.0, from.1));
    let sizes = widths(cx, &view);
    assert!(sizes.len() == 2 && spread(&sizes) <= even_to(sizes.len()), "{sizes:?}");
}

#[gpui_kit::test]
fn a_pane_that_closes_while_a_divider_is_held_changes_nothing_when_autobalance_is_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, false, &[A]);
    split(cx, handle, &view, Axis::Columns);
    split(cx, handle, &view, Axis::Columns);
    let from = divider(cx, &view);
    press(cx, handle, from);
    let last = cx.update(|cx| view.read(cx).tabs[0].root.leaves()[2]);
    close(cx, handle, &view, last);
    assert!(cx.update(|cx| view.read(cx).drag.is_some()), "today the drag goes on");
    drag_to(cx, handle, (from.0 + 60.0, from.1));
    release(cx, handle, (from.0 + 60.0, from.1));
    assert_eq!(widths(cx, &view).len(), 2);
}

#[gpui_kit::test]
fn twelve_panes_in_one_tab_are_even_as_they_open_and_as_they_close(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[A]);
    for _ in 0..11 {
        split(cx, handle, &view, Axis::Columns);
    }
    let sizes = widths(cx, &view);
    assert!(sizes.len() == 12 && spread(&sizes) <= even_to(sizes.len()), "twelve panes: {sizes:?}");
    for _ in 0..5 {
        let last = cx.update(|cx| *view.read(cx).tabs[0].root.leaves().last().expect("a pane"));
        close(cx, handle, &view, last);
    }
    let sizes = widths(cx, &view);
    assert!(sizes.len() == 7 && spread(&sizes) <= even_to(sizes.len()), "seven are left, and even: {sizes:?}");
}

#[gpui_kit::test]
fn a_nested_split_is_balanced_along_each_way_and_the_only_pane_of_a_tab_is_left_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[A]);
    assert_eq!(widths(cx, &view).len(), 1);
    split(cx, handle, &view, Axis::Columns);
    split(cx, handle, &view, Axis::Rows);
    // The pane that opened first stands beside a stack of two: half of the width each way.
    let layout = cx.update(|cx| view.read(cx).layout.clone());
    let panes = cx.update(|cx| view.read(cx).tabs[0].root.leaves());
    let (a, b, c) = (layout.rect_of(panes[0]).unwrap(), layout.rect_of(panes[1]).unwrap(), layout.rect_of(panes[2]).unwrap());
    assert!((a.w - b.w).abs() <= even_to(2) && (b.h - c.h).abs() <= even_to(2), "{a:?} {b:?} {c:?}");
    // The stack closes down to one pane: two panes, half each.
    close(cx, handle, &view, panes[2]);
    let sizes = widths(cx, &view);
    assert!(sizes.len() == 2 && spread(&sizes) <= even_to(sizes.len()), "{sizes:?}");
}
