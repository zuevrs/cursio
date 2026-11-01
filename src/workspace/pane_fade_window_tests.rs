//! The panes that are not in front, faded (`fade_inactive`, `fade_window_inactive`: item t2 of `build107_rex_p1a_panes_focus_and_fade`), in a window: the
//! window feeds the model with what a person does (the keyboard going to another pane, a pane that asks, the window going to the back), and the model's
//! answer is read. GPUI's test window on the pinned motion clock; no real agent.

use super::door_tests::{quiet_workspace, tab_of};
use super::pane_fade::Fade;
use super::popover_kit::window;
use super::*;
use crate::config::FadeInactive;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use gpui_kit::test::TestWindowExt as _;
use std::time::Duration;

fn open(cx: &mut TestAppContext, mode: FadeInactive, whole_window: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.fade_inactive = mode;
        ws.config.fade_amount = 0.5;
        ws.config.fade_window_inactive = whole_window;
        tab_of(&mut ws, &[1, 2, 3, 4], "four", window, cx);
        ws
    });
    go_to(cx, handle, &view, 1);
    (guard, handle, view)
}

fn go_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.tabs[0].focused = pane;
            ws.focus_current(window, cx);
        })
    })
    .expect("the window is open");
    frame(cx, handle);
}

fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The fade moves on the motion clock, which in a test is pinned: it moves only by this.
fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    frame(cx, handle);
}

fn fade_of(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Fade {
    cx.update(|cx| view.read(cx).fades.of(pane, crate::widgets::now()))
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    pass(cx, handle, Duration::from_millis(400));
}

#[gpui_kit::test]
fn with_the_setting_at_none_no_pane_is_faded_whoever_has_the_keyboard(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, FadeInactive::None, false);
    settle(cx, handle);
    for pane in 1..=4 {
        assert_eq!(fade_of(cx, &view, pane), Fade::NONE, "pane {pane}");
    }
    go_to(cx, handle, &view, 3);
    settle(cx, handle);
    assert!((1..=4).all(|pane| fade_of(cx, &view, pane).is_none()));
}

#[gpui_kit::test]
fn the_pane_in_front_is_never_faded_and_the_others_are_by_the_mode_and_the_amount(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for (mode, surface, content) in [(FadeInactive::Surface, 0.5, 0.0), (FadeInactive::Content, 0.0, 0.5), (FadeInactive::Both, 0.5, 0.5)] {
        let (_guard, handle, view) = open(cx, mode, false);
        settle(cx, handle);
        assert_eq!(fade_of(cx, &view, 1), Fade::NONE, "{mode:?}: the pane that has the keyboard");
        for pane in 2..=4 {
            let fade = fade_of(cx, &view, pane);
            assert!((fade.surface - surface).abs() < 1e-3 && (fade.content - content).abs() < 1e-3, "{mode:?}, pane {pane}: {fade:?}");
        }
        go_to(cx, handle, &view, 3);
        settle(cx, handle);
        assert_eq!(fade_of(cx, &view, 3), Fade::NONE, "{mode:?}: it went to pane 3");
        let one = fade_of(cx, &view, 1);
        assert!((one.surface - surface).abs() < 1e-3 && (one.content - content).abs() < 1e-3, "{mode:?}: and pane 1 fades: {one:?}");
    }
}

#[gpui_kit::test]
fn a_pane_that_asks_the_person_never_fades(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, FadeInactive::Both, false);
    settle(cx, handle);
    assert!(!fade_of(cx, &view, 2).is_none(), "pane 2 fades while it asks nothing");
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.queue_view.insert(2, crate::waiting::Standing::Asks("May I run the tests?".to_string()));
            cx.notify();
        })
    });
    settle(cx, handle);
    assert_eq!(fade_of(cx, &view, 2), Fade::NONE, "the pane that asks is clear");
    assert!(!fade_of(cx, &view, 3).is_none(), "the others still fade");
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.queue_view.clear();
            cx.notify();
        })
    });
    settle(cx, handle);
    assert!(!fade_of(cx, &view, 2).is_none(), "and it fades again when it asks no more");
}

#[gpui_kit::test]
fn a_window_that_is_not_in_front_fades_every_pane_only_when_the_setting_says(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for (whole_window, pane_in_front) in [(false, Fade::NONE), (true, Fade { surface: 0.0, content: 0.5 })] {
        let (_guard, handle, view) = open(cx, FadeInactive::None, whole_window);
        settle(cx, handle);
        crate::notify::pretend_active(Some(false));
        settle(cx, handle);
        let fade = fade_of(cx, &view, 1);
        crate::notify::pretend_active(None);
        assert!(
            (fade.surface - pane_in_front.surface).abs() < 1e-3 && (fade.content - pane_in_front.content).abs() < 1e-3,
            "window setting {whole_window}: the pane that has the keyboard of a window that is away is {fade:?}"
        );
    }
}

#[gpui_kit::test]
fn a_fade_is_drawn_for_a_change_of_focus_and_not_for_every_frame(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, FadeInactive::Content, false);
    settle(cx, handle);
    let rests = cx.update(|cx| !view.read(cx).fades.moving());
    assert!(rests, "after the fade the model asks for no frame");
    go_to(cx, handle, &view, 2);
    let moves = cx.update(|cx| view.read(cx).fades.moving());
    assert!(moves, "a change of focus starts a fade");
    let mid = fade_of(cx, &view, 1);
    assert!(mid.content < 0.5, "pane 1 has begun to fade and not arrived: {mid:?}");
    for _ in 0..30 {
        frame(cx, handle);
    }
    let still = fade_of(cx, &view, 1);
    assert_eq!(still, mid, "frames drawn with no time passing change nothing");
    settle(cx, handle);
    assert!(!cx.update(|cx| view.read(cx).fades.moving()), "and it is at rest again");
    let one = fade_of(cx, &view, 1);
    assert!((one.content - 0.5).abs() < 1e-3, "{one:?}");
}

#[gpui_kit::test]
fn describe_tells_each_faded_pane_and_never_the_pane_in_front(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, FadeInactive::Surface, false);
    settle(cx, handle);
    let text = cx.update(|cx| view.read(cx).describe(cx));
    assert!(!text.contains("fade: pane 1 "), "the pane in front is not told: {text}");
    for pane in 2..=4 {
        assert!(text.contains(&format!("fade: pane {pane} surface 0.50 content 0.00\n")), "pane {pane} is told: {text}");
    }
}

#[gpui_kit::test]
fn describe_says_nothing_of_a_fade_where_nothing_is_set_to_fade(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, FadeInactive::None, false);
    settle(cx, handle);
    let text = cx.update(|cx| view.read(cx).describe(cx));
    assert!(!text.contains("fade: "), "no line of a fade: {text}");
}

#[gpui_kit::test]
fn a_tab_with_one_pane_and_a_tab_that_is_left_have_nothing_to_fade(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.fade_inactive = FadeInactive::Both;
        tab_of(&mut ws, &[1], "one", window, cx);
        ws
    });
    settle(cx, handle);
    assert_eq!(fade_of(cx, &view, 1), Fade::NONE, "a pane alone is the pane in front");
}
