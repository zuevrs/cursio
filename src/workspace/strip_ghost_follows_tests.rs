//! A tab that is carried stays with the strip as it stands NOW (b3873). The picture of the carried chip is held with the box of the strip (`tabs::band`), and that box was read once,
//! when the chip was picked up, so a window that was made narrower between the pick-up and the drop was not followed: the chip was held with a strip that was no longer there and went
//! where the pointer went, far past the end of the strip that was. The box is asked for in every frame. What is read is where the window painted the carried picture, with the pointer put
//! a long way past the end of the strip as it is after the resize, and still inside the strip as it was before it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::tabs::band::MOST;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point, px, size};
use std::time::Duration;

/// How far the box that holds a chip reaches past the tabs of the strip at each end, in points (`SHADOW_ROOM`), and how far a place that a probe read may be from the one worked out.
const SHADOW: f32 = 10.0;
const WITHIN: f32 = 1.5;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with four tabs of one pane each, the first in front, drawn once.
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for n in 0..4u32 {
            tab_of(&mut ws, &[n + 1], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// Time passes past every glide of the window, and a frame is drawn.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The window is `width` points wide, and drawn.
fn made_as_wide_as(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(size(px(width), px(800.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// The place of the control `name` as it was drawn: its left and top edge, its width and its height.
fn place(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) -> [f32; 4] {
    let all = spots(cx, handle, prefix);
    *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()))
}

fn pointer(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), pressed: bool) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseMoveEvent { position: point(px(x), px(y)), pressed_button: pressed.then_some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_chip_carried_while_the_window_is_made_narrower_is_held_with_the_strip_as_it_is_then(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx);
    made_as_wide_as(cx, handle, 1500.0);
    let before = place(cx, handle, "tab-strip", "tab-strip");
    let chip = place(cx, handle, "tab-", "tab-0");
    let start = (chip[0] + chip[2] / 2.0, chip[1] + chip[3] / 2.0);
    // The chip is taken and carried a little way: it is in the hand.
    cx.update_window(handle, |_, window, cx| {
        let down = MouseDownEvent { button: MouseButton::Left, position: point(px(start.0), px(start.1)), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(down.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    pointer(cx, handle, (start.0 + 6.0, start.1), true);
    pointer(cx, handle, (start.0 + 10.0, start.1), true);
    place(cx, handle, "tab-ghost", "tab-ghost");

    // The window is made narrower while it is: the strip ends well before where it ended.
    made_as_wide_as(cx, handle, 800.0);
    let now = place(cx, handle, "tab-strip", "tab-strip");
    let (end_before, end_now) = (before[0] + before[2], now[0] + now[2]);
    assert!(end_now + 5.0 * WITHIN < end_before, "the strip ends before where it ended, by more than a place is read to: it ended at {end_before} and ends at {end_now}");

    // The pointer goes to a place past the end of the strip as it is now, which was inside the strip as it was. Mended to the new fact (b4148, every tab can be torn out): this pin put the
    // pointer 400 points past the end of the strip, which is outside the window that was made 800 wide, and a tab carried that far from its row is the picture of the window it would become
    // and not the chip that the band holds. The place is now just past what the band lets a chip go (`SHADOW` and `MOST`), which is inside the window and the strip's row.
    let far = (end_now + SHADOW + MOST + 20.0, start.1);
    pointer(cx, handle, far, true);
    let ghost = place(cx, handle, "tab-ghost", "tab-ghost");
    let edge = ghost[0] + ghost[2];
    assert!(
        edge <= end_now + SHADOW + MOST + WITHIN,
        "the chip is held with the strip that there is, which ends at {end_now}: its far edge is at {edge}, where the pointer at {} has it, and the band lets it go no further than {} out of the box of the strip",
        far.0,
        MOST
    );

    cx.update_window(handle, |_, window, cx| {
        let up = MouseUpEvent { button: MouseButton::Left, position: point(px(far.0), px(far.1)), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(up.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}
