//! The place that takes hold of a divider (`pane_divider::hit_rect`): the gap between two panes is all the room a divider takes, and the hand is given more than the gap, so that
//! it does not have to find it. The place lies under the panes, so a press that a pane's own control takes is that control's, and a press that nobody took reaches the divider from
//! the room round a pane's screen too. Where a pane's text begins at its edge (`terminal.padding` of nought) the screen takes presses there and the place is no wider than the gap.
//! The window is GPUI's test platform; the panes are stand-ins, and a divider is held and moved by the pointer's own events. What the divider looks like is not pinned: the tests say
//! which presses reach it and which do not.

use super::door_tests::{quiet_workspace, tab_of};
use super::pane_divider::{hit_rect, HIT, REACH};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};

/// The panes of the tests: far from the small numbers that a new pane is given by the test server.
const A: PaneId = 301;
const B: PaneId = 302;

#[test]
fn the_place_is_centred_on_the_gap_and_as_long_as_the_gap_along_the_divider() {
    let columns = Rect::new(400.0, 10.0, GAP, 600.0);
    let zone = hit_rect(columns, Axis::Columns, REACH);
    assert_eq!((zone.y, zone.h), (columns.y, columns.h), "along a divider between columns it is the gap's own length");
    assert_eq!(zone.w, HIT, "across it is the thickness that a divider is taken by");
    assert_eq!(zone.x + zone.w / 2.0, columns.x + columns.w / 2.0, "centred on the gap");
    let rows = Rect::new(10.0, 300.0, 700.0, GAP);
    let zone = hit_rect(rows, Axis::Rows, REACH);
    assert_eq!((zone.x, zone.w), (rows.x, rows.w), "and the same along a divider between rows");
    assert_eq!(zone.h, HIT);
    assert_eq!(zone.y + zone.h / 2.0, rows.y + rows.h / 2.0);
}

#[test]
fn the_reach_is_what_the_place_has_past_the_gap_on_each_side_and_none_leaves_the_gap_as_it_is() {
    assert_eq!(REACH * 2.0 + GAP, HIT, "the gap and the reach on each side are all of the place");
    let gap = Rect::new(100.0, 0.0, GAP, 300.0);
    assert_eq!(hit_rect(gap, Axis::Columns, 0.0), gap, "a pane with no room at its edge gives the divider no more than the gap");
    let half = hit_rect(gap, Axis::Columns, 2.0);
    assert_eq!((half.x, half.w), (gap.x - 2.0, gap.w + 4.0));
    assert_eq!(hit_rect(gap, Axis::Columns, -3.0), gap, "a reach below nothing is nothing");
}

/// A tab of the panes `ids` side by side, each split at a half, with the room round a terminal's text `padding` points (the usual one where none is given), and a frame
/// drawn, so that the window knows the layout it begins with.
fn open(cx: &mut TestAppContext, ids: &[PaneId], padding: Option<f32>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        if let Some(padding) = padding {
            ws.config.terminal.padding = Some(padding);
        }
        tab_of(&mut ws, ids, "zone", window, cx);
        ws
    });
    frame(cx, handle);
    (guard, handle, view)
}

fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The widths of the panes of the tab in front, from the first to the last, as the window laid them out.
fn widths(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<f32> {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].root.leaves().iter().map(|id| ws.layout.rect_of(*id).expect("the pane is laid out").w).collect()
    })
}

/// Whether the two panes are as wide as each other, to the point that the rounding of the layout may take.
fn even(sizes: &[f32]) -> bool {
    sizes.len() == 2 && (sizes[0] - sizes[1]).abs() <= 1.0
}

/// The middle of the first divider's gap, in the window's own points.
fn middle(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (f32, f32) {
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

/// A press `off` points to the right of the gap's middle, a pull of `by` points to the right, and the let go: the widths of the panes while it was pulled.
fn pull(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, off: f32, by: f32) -> Vec<f32> {
    let at = middle(cx, view);
    press(cx, handle, (at.0 + off, at.1));
    drag_to(cx, handle, (at.0 + off + by, at.1));
    let sizes = widths(cx, view);
    release(cx, handle, (at.0 + off + by, at.1));
    sizes
}

#[gpui_kit::test]
fn a_press_on_the_gap_takes_the_divider(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[A, B], None);
    assert!(even(&widths(cx, &view)), "a new split is at the middle");
    let sizes = pull(cx, handle, &view, 0.0, 80.0);
    assert!(sizes[0] - sizes[1] > 100.0, "a press on the middle of the gap and a pull to the right moves the divider: {sizes:?}");
}

/// The gap reaches half its width on each side of its middle; a press a little past that lands in the room round the pane, which is where the place reaches.
#[gpui_kit::test]
fn a_press_beside_the_gap_inside_the_place_takes_the_divider_from_either_pane(cx: &mut TestAppContext) {
    let beside = GAP / 2.0 + 2.0;
    assert!(beside < HIT / 2.0, "the test's press is inside the place");
    for off in [beside, -beside] {
        let (_guard, handle, view) = open(cx, &[A, B], None);
        let sizes = pull(cx, handle, &view, off, 80.0);
        assert!(sizes[0] - sizes[1] > 100.0, "a press {off} points from the middle of the gap is inside the place and takes the divider: {sizes:?}");
    }
}

#[gpui_kit::test]
fn a_press_past_the_place_is_the_panes_own_and_takes_no_divider(cx: &mut TestAppContext) {
    for off in [HIT / 2.0 + 3.0, -(HIT / 2.0 + 3.0)] {
        let (_guard, handle, view) = open(cx, &[A, B], None);
        let sizes = pull(cx, handle, &view, off, 80.0);
        assert!(even(&sizes), "a press {off} points from the middle of the gap is past the place: the panes keep their halves {sizes:?}");
    }
}

/// Where the pane's text begins at its edge the gap is all that takes the divider (the screen takes the presses past it, and begins a selection with them), and the gap takes it still.
#[gpui_kit::test]
fn where_the_text_begins_at_the_edge_of_the_pane_the_gap_takes_the_divider_still(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[A, B], Some(0.0));
    let sizes = pull(cx, handle, &view, 0.0, 80.0);
    assert!(sizes[0] - sizes[1] > 100.0, "the gap itself takes it: {sizes:?}");
}

/// The reach is held to the room that the pane keeps round its text, at the sides for a divider between columns and under the last row for one between rows.
#[gpui_kit::test]
fn the_reach_is_held_to_the_room_round_the_text(cx: &mut TestAppContext) {
    for (padding, columns, rows) in [(0.0, 0.0, 0.0), (3.0, 3.0, 1.0), (12.0, REACH, REACH)] {
        let (_guard, _handle, view) = open(cx, &[A, B], Some(padding));
        let (across, down) = cx.update(|cx| (view.read(cx).divider_reach(Axis::Columns), view.read(cx).divider_reach(Axis::Rows)));
        assert_eq!((across, down), (columns, rows), "a text room of {padding} points");
    }
}

/// The room is two numbers (`padding_x` at the sides, `padding_y` under the last row) and the reach follows each for its own axis, whatever the older key says: a number that is not
/// said is the usual room (the older key's own number is read for it only where a file says that key, which the test above covers).
#[gpui_kit::test]
fn the_reach_follows_each_of_the_two_numbers_of_the_room(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, &[A, B], None);
    let reach = |cx: &mut TestAppContext, x: Option<f32>, y: Option<f32>| {
        cx.update(|cx| {
            view.update(cx, |ws, _| {
                ws.config.terminal.padding_x = x;
                ws.config.terminal.padding_y = y;
                (ws.divider_reach(Axis::Columns), ws.divider_reach(Axis::Rows))
            })
        })
    };
    assert_eq!(reach(cx, Some(3.0), Some(1.0)), (3.0, 1.0), "each axis has its own number");
    assert_eq!(reach(cx, Some(0.0), None), (0.0, REACH.min(crate::config::PADDING_Y_USUAL)), "the sides alone: the bottom is the usual room");
    assert_eq!(reach(cx, None, Some(0.0)), (REACH.min(crate::config::PADDING_USUAL), 0.0), "the bottom alone: the sides are the usual room");
}

/// A press in the room round the pane's screen that the place reaches into is still a press on the pane: it gives the pane the keyboard, as it did before the place was wider.
#[gpui_kit::test]
fn a_press_in_the_margin_of_a_pane_still_gives_that_pane_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[A, B], None);
    let at = middle(cx, &view);
    let focused = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).tabs[view.read(cx).active].focused);
    let (right, left) = ((at.0 + GAP / 2.0 + 2.0, at.1), (at.0 - (GAP / 2.0 + 2.0), at.1));
    press(cx, handle, right);
    assert_eq!(focused(cx), B, "the press landed on the second pane's margin");
    release(cx, handle, right);
    press(cx, handle, left);
    assert_eq!(focused(cx), A, "and the one on the other side is the first pane's");
    release(cx, handle, left);
}
