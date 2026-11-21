//! What the hand and the keys do to the sizes of the panes and to the line round the one that has the keyboard, in a window (`pane_divider.rs`, `pane_fade.rs`, the
//! Equalize command; zone S6 of the Rex polish pass, rule 18: the numbers are Rex Beta's). GPUI's test window; the panes are stand-ins that the server does not know,
//! and a divider is held and moved by the pointer's own events.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};

/// The panes of the tests. Their numbers are far from the small ones that a new pane is given by the test server, which a stand-in pane must not share.
const A: PaneId = 201;
const B: PaneId = 202;
const C: PaneId = 203;

/// A tab of the panes `ids` side by side, each split at a half, and a frame drawn, so that the window knows the layout it begins with.
fn open(cx: &mut TestAppContext, ids: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, ids, "sizes", window, cx);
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

fn spread(sizes: &[f32]) -> f32 {
    sizes.iter().cloned().fold(f32::MIN, f32::max) - sizes.iter().cloned().fold(f32::MAX, f32::min)
}

/// Whether two panes are as wide as each other, to the point that the rounding of the layout may take.
fn even_pair(sizes: &[f32]) -> bool {
    sizes.len() == 2 && spread(sizes) <= 1.0
}

/// The most that the widths of `n` panes in a row that are even may differ: every split takes the gap between its two sides from the room of the panes after it.
fn even_to(n: usize) -> f32 {
    GAP * (2..n).map(|j| 1.0 / j as f32).sum::<f32>() + 1.0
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

#[gpui_kit::test]
fn a_divider_dragged_near_the_middle_takes_it_and_one_that_this_drag_took_there_keeps_it_a_little_farther_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[A, B]);
    let middle = divider(cx, &view);
    assert!(even_pair(&widths(cx, &view)), "a new split is at the middle: {:?}", widths(cx, &view));
    press(cx, handle, middle);
    // A divider picked up at the middle is not held yet: twelve points off is past the ten that it is taken from, so it follows the pointer.
    drag_to(cx, handle, (middle.0 + 12.0, middle.1));
    let sizes = widths(cx, &view);
    assert!(sizes[0] - sizes[1] > 20.0, "12 points off a divider that the drag has not taken to the middle follows the pointer: {sizes:?}");
    // Six points off, inside the ten: the divider is at the middle and not at the pointer.
    drag_to(cx, handle, (middle.0 + 6.0, middle.1));
    assert!(even_pair(&widths(cx, &view)), "6 points off the middle the divider takes it: {:?}", widths(cx, &view));
    // Twelve points off, past ten and inside sixteen: a divider that this drag took to the middle keeps it.
    drag_to(cx, handle, (middle.0 + 12.0, middle.1));
    assert!(even_pair(&widths(cx, &view)), "12 points off a divider that is held at the middle keeps it: {:?}", widths(cx, &view));
    // Twenty points off, past sixteen: it is let go and follows the pointer (the first pane is wider by twice the way, for the second is narrower by it).
    drag_to(cx, handle, (middle.0 + 20.0, middle.1));
    let sizes = widths(cx, &view);
    assert!(sizes[0] - sizes[1] > 30.0, "20 points off it follows the pointer: {sizes:?}");
    // Back at twelve points off it is not held, so ten is the reach and the pointer is followed.
    drag_to(cx, handle, (middle.0 + 12.0, middle.1));
    let sizes = widths(cx, &view);
    assert!(sizes[0] - sizes[1] > 20.0, "12 points off a divider that was let go follows the pointer: {sizes:?}");
    // And at six on the other side it takes the middle again.
    drag_to(cx, handle, (middle.0 - 6.0, middle.1));
    assert!(even_pair(&widths(cx, &view)), "6 points off on the other side: {:?}", widths(cx, &view));
    release(cx, handle, (middle.0 - 6.0, middle.1));
}

#[gpui_kit::test]
fn a_divider_that_is_held_has_a_layer_over_the_window_that_carries_its_cursor(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[A, B]);
    assert!(spots(cx, handle, "divider-shield").is_empty(), "no layer while no divider is held");
    let middle = divider(cx, &view);
    press(cx, handle, middle);
    let held = spots(cx, handle, "divider-shield");
    let at = *held.get("divider-shield").expect("a divider that is held has a layer that carries its cursor over the window");
    let (right, bottom) = cx.update(|cx| {
        let panes = &view.read(cx).layout.panes;
        (panes.iter().map(|(_, rect)| rect.right()).fold(0.0, f32::max), panes.iter().map(|(_, rect)| rect.bottom()).fold(0.0, f32::max))
    });
    assert!(at[0] <= 1.0 && at[1] <= 1.0, "it starts at the window's corner: {at:?}");
    assert!(at[0] + at[2] >= right - 1.0 && at[1] + at[3] >= bottom - 1.0, "it covers every pane, so the pointer keeps the cursor wherever it goes: {at:?} over {right} x {bottom}");
    // The pointer that has gone from the strip with the button down is still over the layer, which is what keeps the cursor.
    drag_to(cx, handle, (middle.0 + 200.0, middle.1 + 150.0));
    assert!(spots(cx, handle, "divider-shield").contains_key("divider-shield"), "the layer stays while the divider is held");
    release(cx, handle, (middle.0 + 200.0, middle.1 + 150.0));
    assert!(spots(cx, handle, "divider-shield").is_empty(), "and goes when the divider is let go");
}

/// What the test tells the window about being in front (`notify::pretend_active`), taken back when the test ends, however it ends.
struct Pretend;

impl Pretend {
    fn in_front(&self, front: bool) {
        crate::notify::pretend_active(Some(front));
    }
}

impl Drop for Pretend {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

#[gpui_kit::test]
fn the_line_round_the_pane_in_front_is_a_third_as_strong_in_a_window_that_is_not_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[A, B]);
    let window_is = Pretend;
    window_is.in_front(true);
    frame(cx, handle);
    let in_front = cx.update(|cx| view.read(cx).card_edge(true));
    // The theme's own line is a faint white (0.16 in the test theme): what is asked here is that it is drawn at all, and the next lines say how much of it is.
    assert!(in_front.a > 0.1, "the line of a split tab is drawn: {in_front:?}");
    window_is.in_front(false);
    frame(cx, handle);
    let behind = cx.update(|cx| view.read(cx).card_edge(true));
    assert!((behind.a - in_front.a * 0.35).abs() < 0.01, "a window that is not in front draws it at 0.35 of its strength: {in_front:?} -> {behind:?}");
    assert!(behind.h == in_front.h && behind.s == in_front.s && behind.l == in_front.l, "it is the same colour, only less of it");
    window_is.in_front(true);
    frame(cx, handle);
    let back = cx.update(|cx| view.read(cx).card_edge(true));
    assert!((back.a - in_front.a).abs() < 0.001, "the window that comes back to the front has the whole line again: {back:?}");
}

#[gpui_kit::test]
fn equalize_gives_every_pane_an_even_share_and_not_every_split_a_half(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[A, B, C]);
    let before = widths(cx, &view);
    assert!(before[0] > 1.9 * before[1], "a row of three begins as a half and two quarters: {before:?}");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::EqualizePanes, window, cx))).expect("the window is open");
    frame(cx, handle);
    let after = widths(cx, &view);
    assert!(spread(&after) <= even_to(3), "Equalize panes makes a row of three a third each (as Rex Beta shares them): {after:?}");
}

#[gpui_kit::test]
fn a_pane_that_is_carried_wears_a_closed_hand_wherever_the_pointer_goes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[A, B]);
    let [x, y, w, h] = *spots(cx, handle, "pane-drag-").get(&format!("pane-drag-{B}")).expect("the head of the second pane is drawn");
    let start = (x + w / 2.0, y + h / 2.0);
    press(cx, handle, start);
    drag_to(cx, handle, (start.0 + 6.0, start.1 + 6.0));
    drag_to(cx, handle, (start.0 + 9.0, start.1 + 9.0));
    assert_eq!(cx.update(|cx| view.read(cx).carrying), Some(B), "the pane is taken up by its head");
    // The head wears an open hand at rest and the carry begins with that one; the moves that follow make it a closed hand, which is the same wherever the pointer is.
    drag_to(cx, handle, (start.0 + 40.0, start.1 + 30.0));
    assert_eq!(cx.update(|cx| cx.active_drag_cursor_style()), Some(gpui_kit::CursorStyle::ClosedHand), "a pane in the hand is in a closed hand");
    drag_to(cx, handle, (start.0 - 300.0, start.1 + 200.0));
    assert_eq!(cx.update(|cx| cx.active_drag_cursor_style()), Some(gpui_kit::CursorStyle::ClosedHand), "and it still is far from the head it was taken by");
}
