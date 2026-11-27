//! A tab torn out into a window of its own (`tab_tear.rs`, `tabs::tear`) in windows of GPUI's test platform, through the real input path: a press, moves with the button down, a release. What is read
//! is the picture that follows the pointer (the chip of the strip or the pill of the list while the tab would not be torn out, the window it would become while it would be), what the window holds
//! after the tab is let go, and where the new window is. How far the pointer must be, and where a window goes, are numbers of `tabs/tear.rs`.

use super::agent_window_move_tests::{seat_of, tab_panes, three_tabs};
use super::agent_window_tests::draw;
use super::list_gap_window_tests::{glide as list_glide, pick_up as list_pick_up, release as list_release, rows, settle as list_settle};
use super::popover_kit::spots;
use super::tab_list_rows_tests::{agent as agent_status, open as open_list, set};
use super::*;
use crate::tabs::tear;
use crate::wire::AgentState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext};
use std::time::Duration;

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn at(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseMoveEvent { position: at(x, y), pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseUpEvent { button: MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// Where the control `name` was drawn: its left and top edge, its width and its height.
fn place(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> Option<[f32; 4]> {
    spots(cx, handle, name).get(name).copied()
}

/// The chip `name` is taken up in its middle and carried a little way along the strip; where it was taken.
fn pick_up(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    let [x, y, w, h] = place(cx, handle, name).unwrap_or_else(|| panic!("{name} is not drawn"));
    let start = (x + w / 2.0, y + h / 2.0);
    press(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1));
    glide(cx, handle, (start.0 + 10.0, start.1));
    (start.0 + 10.0, start.1)
}

/// The first window of `three_tabs` (a screen, the Thread of pane 2 and a screen), with tab `front` in front and drawn.
fn scene(cx: &mut TestAppContext, front: usize) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, first) = three_tabs(cx);
    cx.update(|cx| first.update(cx, |ws, _| ws.active = front));
    draw(cx, handle);
    settle(cx, handle);
    (guard, handle, first)
}

/// How many windows hold an agent that was taken out of the first one.
fn windows_out(cx: &mut TestAppContext, first: &Entity<Workspace>) -> usize {
    cx.update(|cx| first.read(cx).moved.len())
}

fn bounds_of(cx: &mut TestAppContext, handle: AnyWindowHandle) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    cx.update_window(handle, |_, window, _| window.window_bounds().get_bounds()).expect("the window is open")
}

#[gpui_kit::test]
fn the_chip_of_an_agent_in_front_is_the_picture_of_a_window_where_it_would_be_torn_out_and_a_chip_where_it_would_not(cx: &mut TestAppContext) {
    // Time stands still but for `settle`, so that what grows is read at the moment it starts and again when it is whole.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, first) = scene(cx, 1);
    let along = pick_up(cx, handle, "tab-1");
    assert!(place(cx, handle, "tab-ghost").is_some() && place(cx, handle, "tab-tear").is_none(), "carried along the strip it is a chip");

    // Far below the strip, over the panes, which do not offer to take the tab that is in front: it would be a window.
    let far = (along.0, along.1 + tear::AT + 150.0);
    glide(cx, handle, far);
    assert!(place(cx, handle, "tab-ghost").is_none(), "the chip is gone");
    let first_look = place(cx, handle, "tab-tear").expect("the window it would become follows the pointer");
    settle(cx, handle);
    glide(cx, handle, far);
    let grown = place(cx, handle, "tab-tear").expect("and stays");
    if crate::widgets::moves() {
        assert!(grown[2] > first_look[2], "it grows from the chip: {first_look:?}, then {grown:?}");
    }
    assert!((grown[0] + grown[2] / 2.0 - far.0).abs() <= 1.5, "the pointer is in the middle of it, across: {grown:?} at {far:?}");
    assert!((0.0..60.0).contains(&(far.1 - grown[1])), "and on its bar: {grown:?} at {far:?}");

    // Brought back to the strip it shrinks into the chip as it grew (Rex's morph runs both ways), and carried far again it grows from the chip again. Mended to the new fact (b4148): the chip
    // was back in the frame in which the pointer came back; the picture now goes back into it, so it is the chip once the morph has run.
    glide(cx, handle, along);
    if crate::widgets::moves() {
        assert!(place(cx, handle, "tab-tear").is_some(), "back at the strip the picture is on its way into the chip, and not gone at once");
    }
    settle(cx, handle);
    assert!(place(cx, handle, "tab-tear").is_none() && place(cx, handle, "tab-ghost").is_some(), "back at the strip it is a chip");
    glide(cx, handle, far);
    let again = place(cx, handle, "tab-tear").expect("far again it is the window again");
    if crate::widgets::moves() {
        assert!(again[2] < grown[2], "from the chip again: {again:?} after {grown:?}");
    }

    // Let go near the strip it is not torn out.
    glide(cx, handle, along);
    release(cx, handle, along);
    assert_eq!(windows_out(cx, &first), 0, "no window was made");
    assert_eq!(tab_panes(cx, &first).len(), 3, "and every tab is where it was");
}

#[gpui_kit::test]
fn an_agent_in_front_let_go_far_from_the_strip_over_the_panes_becomes_a_window_that_has_the_pointer_on_its_bar(cx: &mut TestAppContext) {
    let (_guard, handle, first) = scene(cx, 1);
    let along = pick_up(cx, handle, "tab-1");
    let far = (along.0, along.1 + tear::AT + 150.0);
    glide(cx, handle, far);
    release(cx, handle, far);

    let (agent_handle, agent) = seat_of(cx, &first, 2);
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![3]], "its tab went with it, and the others stayed");
    assert_eq!(tab_panes(cx, &agent), vec![vec![2]], "the new window holds the agent and nothing else");
    let (here, there) = (bounds_of(cx, handle), bounds_of(cx, agent_handle));
    let pointer = (f32::from(here.origin.x) + far.0, f32::from(here.origin.y) + far.1);
    let (left, top, right, bottom) = (f32::from(there.left()), f32::from(there.top()), f32::from(there.right()), f32::from(there.bottom()));
    assert!(left <= pointer.0 && pointer.0 <= right && top <= pointer.1 && pointer.1 <= bottom, "the pointer is in the new window: {pointer:?} in {there:?}");
    assert!(left >= 0.0 && top >= 0.0, "and the window is on the screen: {there:?}");
}

#[gpui_kit::test]
fn an_agent_let_go_with_the_pointer_outside_the_window_becomes_a_window_too(cx: &mut TestAppContext) {
    let (_guard, handle, first) = scene(cx, 1);
    let along = pick_up(cx, handle, "tab-1");
    let out = (along.0, -120.0);
    glide(cx, handle, out);
    release(cx, handle, out);
    let (_, agent) = seat_of(cx, &first, 2);
    assert_eq!(tab_panes(cx, &agent), vec![vec![2]], "the agent is in a window of its own");
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![3]]);
}

#[gpui_kit::test]
fn a_tab_that_is_not_in_front_is_offered_to_the_panes_and_stays_a_chip_over_them_and_a_drop_there_is_the_merge_it_always_was(cx: &mut TestAppContext) {
    // The Thread is not the tab in front: the room of the panes offers to take it in (`Move into current tab`), so it is not torn out there.
    let (_guard, handle, first) = scene(cx, 0);
    let along = pick_up(cx, handle, "tab-1");
    let over_the_panes = (along.0, along.1 + tear::AT + 150.0);
    glide(cx, handle, over_the_panes);
    assert!(place(cx, handle, "tab-tear").is_none(), "over the panes it is not the picture of a window");
    assert!(place(cx, handle, "tab-ghost").is_some(), "it is the chip");
    release(cx, handle, over_the_panes);
    assert_eq!(windows_out(cx, &first), 0, "no window was made");
    assert_eq!(tab_panes(cx, &first), vec![vec![1, 2], vec![3]], "the tab went into the one in front, as the offer says");
}

// Mended to the new fact (b4148, one way to tear a tab for every kind of tab): this pin said that the tab of a screen is a chip however far it is carried and makes no window, because only an
// agent was torn out. The program of a screen is held by the session server and goes on in the new window, so the tab of a screen is the picture of a window and is torn out as an agent's is.
#[gpui_kit::test]
fn the_tab_of_a_screen_is_the_picture_of_a_window_and_is_torn_out_as_an_agents_is(cx: &mut TestAppContext) {
    let (_guard, handle, first) = scene(cx, 0);
    let along = pick_up(cx, handle, "tab-0");
    let far = (along.0, along.1 + tear::AT + 150.0);
    glide(cx, handle, far);
    assert!(place(cx, handle, "tab-tear").is_some() && place(cx, handle, "tab-ghost").is_none(), "carried far it is the window it would become");
    glide(cx, handle, (along.0, -120.0));
    release(cx, handle, (along.0, -120.0));
    assert_eq!(windows_out(cx, &first), 1, "and let go outside the window it makes one");
    assert_eq!(tab_panes(cx, &first), vec![vec![2], vec![3]]);
}

// Mended to the new fact (b4148): this pin said that only the tab of an agent that stands alone can be torn out (`[false, true, false]`, and none once another pane stands beside the agent). Any tab can be,
// and a tab of several panes sends the pane in front of it and keeps the others (`tab_tear_kinds_tests.rs`).
#[gpui_kit::test]
fn every_tab_can_be_torn_out_also_one_with_another_pane_beside_it(cx: &mut TestAppContext) {
    let (_guard, handle, first) = scene(cx, 1);
    let can = |cx: &mut TestAppContext| -> Vec<bool> { cx.update(|cx| first.read(cx).tabs.iter().map(|tab| first.read(cx).can_tear(tab.id)).collect()) };
    assert_eq!(can(cx), vec![true, true, true], "the tab of the Thread and the two of screens");
    let _ = handle.update(cx, |_, window, cx| {
        first.update(cx, |ws, cx| {
            ws.split(Axis::Columns, window, cx);
            for id in ws.tabs[1].root.leaves() {
                ws.session.unregister(id);
            }
        })
    });
    assert_eq!(cx.update(|cx| first.read(cx).tabs[1].root.leaves().len()), 2, "the Thread has a pane beside it");
    assert_eq!(can(cx), vec![true, true, true], "the tab with two panes is torn out too: the pane in front goes and the other stays");
}

#[gpui_kit::test]
fn the_pill_of_an_agent_in_the_list_is_the_picture_of_a_window_far_from_the_list_and_a_drop_there_makes_the_window(cx: &mut TestAppContext) {
    // The agent is the first tab, the one in front, which the room of the panes does not offer to take in.
    let opened = open_list(cx, &[(9871, "one"), (9872, "two"), (9873, "three")], false);
    set(cx, &opened.2, 9871, agent_status(AgentState::Done, None));
    list_settle(cx, &opened);
    let list = rows(cx, &opened)[&1];
    list_pick_up(cx, &opened, 0);
    assert!(place(cx, opened.1, "tab-tear").is_none(), "carried down the list it is the pill");
    // Past the right edge of the list, over the panes: it would be a window.
    let far = (list[0] + list[2] + tear::AT + 150.0, list[1] + 60.0);
    list_glide(cx, &opened, far);
    assert!(place(cx, opened.1, "tab-tear").is_some(), "far from the list it is the window it would become");
    list_glide(cx, &opened, (list[0] + list[2] / 2.0, list[1] + list[3] / 2.0));
    // Mended to the new fact (b4148): the pill was back in the frame in which the pointer came back; the picture now goes back into it as it grew, so it is the pill once the morph has run.
    list_settle(cx, &opened);
    assert!(place(cx, opened.1, "tab-tear").is_none(), "back over the list it is the pill again");
    list_glide(cx, &opened, far);
    list_release(cx, &opened, far);
    list_settle(cx, &opened);
    let (_, torn) = seat_of(cx, &opened.2, 9871);
    assert_eq!(tab_panes(cx, &torn), vec![vec![9871]], "the agent is in a window of its own");
    assert_eq!(tab_panes(cx, &opened.2), vec![vec![9872], vec![9873]], "and the list keeps the other two");
}
