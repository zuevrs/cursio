//! A keyboard move between two panes of ONE tab is quiet (`t3` of `build201_tabs_calm`, A669: «не нравится текущий эффект когда переключаешься на окно внутри таба -
//! полоска сверху. не красивая анимация»). What ran when the keyboard went to another pane of the tab was a strip that grew along the top edge of the new pane
//! (`focus_cue`) and the cards of the tab's stack that swung past each other in the strip (`tab_shuffle`); now the stack stands in its new order on the next frame, the card that
//! takes the front fades in where it stands over 150 ms (`tab_stack::swap_in`, b3326, Rex Beta's own) and the window asks for no frame of its own after that. What fades a pane's
//! tone or ring is the person's own setting and is a short fade (`pane_fade`, `pane_ring`).
//! A window of GPUI's test platform with the motion clock pinned: an animation that was begun does not come to its end by itself there, so one that is asked for
//! is asked for at every refresh of the display for as long as the count goes on, and a count of nothing is no animation.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::AgentIcons;
use crate::widgets::idle_frames_tests::{frames_drawn, watch};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test of the strip gives a pane.
const FIRST: PaneId = 9980;

/// A window of one tab of three Terminals in the look of the stack, with the keyboard on the first, drawn and settled.
fn open(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, crate::widgets::TestStepClockGuard, AnyWindowHandle, Entity<Workspace>) {
    widgets::set_agent_icons(AgentIcons::Plain);
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST, FIRST + 1, FIRST + 2], "three", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    let time = Duration::from_millis(900);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
    (guard, clock, handle, view)
}

/// The keyboard goes to `pane` as a key or a press would take it, and a frame is drawn with what came of it.
fn go_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.focus_pane(pane, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_keyboard_going_to_another_pane_of_the_tab_asks_only_for_the_fade_of_the_card_that_comes_to_the_front_and_the_stack_stands_in_its_new_order_at_once(cx: &mut TestAppContext) {
    let (_guard, _clock, handle, view) = open(cx);
    // This test is about motion: where the system asks for less there is nothing to find out (the other tests of the window say the same).
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        crate::widgets::follow_the_system(cx);
    });
    if !crate::widgets::moves() || crate::widgets::step_mode() {
        eprintln!("pane switch: this run does not show motion (a scripted run, or one that steps it by hand); nothing is counted");
        return;
    }
    let asked = watch(cx, &view);
    let rest = frames_drawn(cx, handle, &asked, 60, 1);
    go_to(cx, handle, &view, FIRST + 1);
    // MENDED to the new fact (b3326, his A1065a: Rex Beta's stack fades in the card that takes the front, over 150 ms, where it stands; nothing travels and nothing swings, A669): this counted no
    // frame at all after the move, and the card that comes to the front asks for the frames of its fade now. The motion clock is pinned here and does not come to the end of a fade by itself, so
    // the fade is seen asking for as long as it is on; the clock is moved past it, and what is counted after that is what the window asks for once everything stands: nothing, as at rest.
    let fading = frames_drawn(cx, handle, &asked, 60, 1);
    let time = Duration::from_millis(300);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    // The last frame of the fade asked for one more before the clock was moved past it: that one is taken up here, and what is counted after it is what the window asks for once everything stands.
    let _ = frames_drawn(cx, handle, &asked, 60, 1);
    let moved = frames_drawn(cx, handle, &asked, 60, 1);
    eprintln!("pane switch: frames asked in a second, at rest {rest}, while the card that took the front fades in {fading}, after the fade {moved}");
    assert!(fading > rest, "the card that took the front fades in and the window asks for its frames: {fading} a second against {rest} at rest");
    assert!(moved <= rest, "the window asks for {moved} frames a second after the fade of the card in front is over, and {rest} at rest: something still moves");
    // The move did happen (a count of nothing after a move that did not is no proof): the pane in front of the stack is the one with the keyboard.
    assert_eq!(cx.update(|cx| view.read(cx).tabs[0].focused), FIRST + 1, "the keyboard is on the second pane, which is the card in front");
}
