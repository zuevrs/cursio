//! Taking the point where dividers meet (`Layout::junctions`): a press there holds all of the dividers that meet, a pull moves them at once, and a press along one of
//! them, away from the point, holds that one alone as it always did. The window is GPUI's test platform; the panes are stand-ins, and the pointer is the test's own events. What
//! the point looks like (its cursor) is not pinned: the tests say which dividers are held and where the panes go.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};

const A: PaneId = 321;
const B: PaneId = 322;
const C: PaneId = 323;
const D: PaneId = 324;

fn split(axis: Axis, first: Node, second: Node) -> Node {
    Node::Split { axis, ratio: 0.5, placed: false, first: Box::new(first), second: Box::new(second) }
}

/// A tab of the panes `ids` laid out as `tree` says, and a frame drawn so that the window knows the layout it begins with.
fn open(cx: &mut TestAppContext, ids: &'static [PaneId], tree: fn() -> Node) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, ids, "junction", window, cx);
        ws.tabs[0].root = tree();
        ws
    });
    frame(cx, handle);
    (guard, handle, view)
}

/// `A | (B over C)`: the divider between B and C begins where the one between A and the others ends.
fn a_t() -> Node {
    split(Axis::Columns, Node::Leaf(A), split(Axis::Rows, Node::Leaf(B), Node::Leaf(C)))
}

/// `(A over B) | (C over D)`, the rows at the same height on both sides: the middle of four.
fn four() -> Node {
    split(Axis::Columns, split(Axis::Rows, Node::Leaf(A), Node::Leaf(B)), split(Axis::Rows, Node::Leaf(C), Node::Leaf(D)))
}

fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn room(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId) -> Rect {
    cx.update(|cx| view.read(cx).layout.rect_of(id).expect("the pane is laid out"))
}

/// The point where the dividers meet, which the tab has one of, in the window's own points.
fn meeting(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (f32, f32) {
    cx.update(|cx| {
        let junctions = &view.read(cx).layout.junctions;
        assert_eq!(junctions.len(), 1, "the tab has one point where dividers meet");
        let (x, y) = junctions[0].at;
        (f32::from(crate::scale::px(x)), f32::from(crate::scale::px(y)))
    })
}

/// How many dividers the pointer has hold of now.
fn held(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).drag.as_ref().map_or(0, |drag| drag.holds.len()))
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), clicks: usize) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: clicks, first_mouse: false };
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

#[gpui_kit::test]
fn a_press_where_two_dividers_meet_holds_both_and_a_pull_moves_both_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[A, B, C], a_t);
    let (a, b, c) = (room(cx, &view, A), room(cx, &view, B), room(cx, &view, C));
    let at = meeting(cx, &view);
    press(cx, handle, at, 1);
    assert_eq!(held(cx, &view), 2, "the divider between A and the others and the one between B and C are both held");
    drag_to(cx, handle, (at.0 + 120.0, at.1 + 60.0));
    let (after_a, after_b, after_c) = (room(cx, &view, A), room(cx, &view, B), room(cx, &view, C));
    assert!(after_a.w > a.w + 100.0, "the divider between the columns went to the right: {} to {}", a.w, after_a.w);
    assert!(after_b.h > b.h + 40.0 && after_c.h < c.h - 40.0, "and the one between the rows went down with it: B {} to {}, C {} to {}", b.h, after_b.h, c.h, after_c.h);
    release(cx, handle, (at.0 + 120.0, at.1 + 60.0));
    assert_eq!(held(cx, &view), 0, "the let go lets both go");
}

#[gpui_kit::test]
fn a_press_up_the_divider_between_the_columns_away_from_the_point_holds_that_divider_alone(cx: &mut TestAppContext) {
    // 100 points above the point, on the divider between A and the others: the divider between B and C is not near.
    let (_guard, handle, view) = open(cx, &[A, B, C], a_t);
    let (a, b) = (room(cx, &view, A), room(cx, &view, B));
    let at = meeting(cx, &view);
    let up = (at.0, at.1 - 100.0);
    press(cx, handle, up, 1);
    assert_eq!(held(cx, &view), 1, "only the divider that was pressed");
    drag_to(cx, handle, (up.0 + 80.0, up.1 + 60.0));
    let (after_a, after_b) = (room(cx, &view, A), room(cx, &view, B));
    assert!(after_a.w > a.w + 60.0, "it moved: {} to {}", a.w, after_a.w);
    assert!((after_b.h - b.h).abs() < 1.0, "and the other did not: {} and {}", b.h, after_b.h);
}

#[gpui_kit::test]
fn a_press_along_the_divider_between_the_rows_away_from_the_point_holds_that_divider_alone(cx: &mut TestAppContext) {
    // 100 points to the right of the point, on the divider between B and C: the divider between A and the others is not near.
    let (_guard, handle, view) = open(cx, &[A, B, C], a_t);
    let (a, b) = (room(cx, &view, A), room(cx, &view, B));
    let at = meeting(cx, &view);
    let along = (at.0 + 100.0, at.1);
    press(cx, handle, along, 1);
    assert_eq!(held(cx, &view), 1, "only the divider that was pressed");
    drag_to(cx, handle, (along.0 + 60.0, along.1 + 50.0));
    let (after_a, after_b) = (room(cx, &view, A), room(cx, &view, B));
    assert!(after_b.h > b.h + 30.0, "it moved: {} to {}", b.h, after_b.h);
    assert!((after_a.w - a.w).abs() < 1.0, "and the first did not: {} and {}", a.w, after_a.w);
}

#[gpui_kit::test]
fn a_double_press_on_the_point_gives_both_their_even_halves_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[A, B, C], a_t);
    let (a, b) = (room(cx, &view, A), room(cx, &view, B));
    let at = meeting(cx, &view);
    press(cx, handle, at, 1);
    drag_to(cx, handle, (at.0 + 120.0, at.1 + 60.0));
    release(cx, handle, (at.0 + 120.0, at.1 + 60.0));
    assert!(room(cx, &view, A).w > a.w + 100.0, "moved");
    let there = meeting(cx, &view);
    press(cx, handle, there, 2);
    assert_eq!(held(cx, &view), 0, "a double press holds nothing");
    let (again_a, again_b) = (room(cx, &view, A), room(cx, &view, B));
    assert!((again_a.w - a.w).abs() <= 1.0 && (again_b.h - b.h).abs() <= 1.0, "both are at their halves: A {} and {}, B {} and {}", a.w, again_a.w, b.h, again_b.h);
}

#[gpui_kit::test]
fn where_four_panes_meet_all_three_dividers_are_held_and_the_two_rows_stay_in_line(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[A, B, C, D], four);
    let (a, c) = (room(cx, &view, A), room(cx, &view, C));
    assert!((a.h - c.h).abs() <= 1.0, "they begin in line");
    let at = meeting(cx, &view);
    press(cx, handle, at, 1);
    assert_eq!(held(cx, &view), 3, "the divider between the halves and the two inside them");
    drag_to(cx, handle, (at.0 - 100.0, at.1 + 70.0));
    let (after_a, after_c) = (room(cx, &view, A), room(cx, &view, C));
    assert!(after_a.w < a.w - 80.0, "the divider between the halves went to the left: {} to {}", a.w, after_a.w);
    assert!(after_a.h > a.h + 50.0 && after_c.h > c.h + 50.0, "and both dividers between rows went down: A {} to {}, C {} to {}", a.h, after_a.h, c.h, after_c.h);
    assert!((after_a.h - after_c.h).abs() <= 1.0, "to the same place");
}
