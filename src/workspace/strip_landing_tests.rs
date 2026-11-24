//! The landing of a pane in the strip (`strip_landing`, b3338), in a window: the card that was let go comes down to the new chip's place as a plate and the chip waits for it; nothing lands
//! where motion is not wanted, off the strip or with no card seen; a chip that is gone ends the landing. The numbers of the move and its stages are tested in `strip_landing.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9840;

struct Scene {
    _guard: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
}

/// A window with three tabs along the top, the first in front, at rest.
fn open(cx: &mut TestAppContext) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for n in 0..3 {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = TabsLayout::Horizontal;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    let scene = Scene { _guard: guard, _clock: clock, handle, view };
    pass(cx, &scene, 600);
    scene
}

/// Time passes (the clock of the window's moves) and frames are drawn with what came of it.
fn pass(cx: &mut TestAppContext, scene: &Scene, millis: u64) {
    let time = Duration::from_millis(millis);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..2 {
        spots(cx, scene.handle, "tab-disc-");
    }
}

/// Where a card was let go.
fn card() -> Rect {
    Rect::new(300.0, 300.0, 180.0, 28.0)
}

/// What the drop on the strip tells the window (`break_pane_out_at` says it): the tab at `ix` is the one the card made, and its chip was told to fade in. The id of the tab is given back.
fn lets_go(cx: &mut TestAppContext, scene: &Scene, ix: usize, from: Option<Rect>, on_the_strip: bool) -> u64 {
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            let tab = ws.tabs[ix].id;
            ws.arrived = Some(tab);
            ws.begin_landing(tab, from, on_the_strip);
            cx.notify();
            tab
        })
    })
}

fn holds(cx: &mut TestAppContext, scene: &Scene, tab: u64) -> bool {
    cx.update(|cx| scene.view.read(cx).landing_holds(tab))
}

fn the_chip_fades_in(cx: &mut TestAppContext, scene: &Scene, tab: u64) -> bool {
    cx.update(|cx| scene.view.read(cx).arrived == Some(tab))
}

/// The middle of a box that the probes read (left, top, width, height).
fn middle(at: [f32; 4]) -> (f32, f32) {
    (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0)
}

fn apart(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

#[gpui_kit::test]
fn a_card_let_go_on_the_strip_comes_down_as_a_plate_to_the_new_chips_place_and_the_chip_waits_for_it(cx: &mut TestAppContext) {
    let scene = open(cx);
    let tab = lets_go(cx, &scene, 1, Some(card()), true);
    assert!(holds(cx, &scene, tab), "the chip waits for the plate from the drop");
    assert!(!the_chip_fades_in(cx, &scene, tab), "it does not fade in on its own: the plate fills it");
    pass(cx, &scene, 20);
    let chip = middle(spots(cx, scene.handle, "tab-1")["tab-1"]);
    let early = middle(*spots(cx, scene.handle, "strip-landing").get("strip-landing").expect("the plate is drawn when it sets out"));
    pass(cx, &scene, 120);
    let later = middle(*spots(cx, scene.handle, "strip-landing").get("strip-landing").expect("and while it is on its way"));
    assert!(apart(later, chip) < apart(early, chip), "it comes nearer the place of its chip as time goes: {early:?} then {later:?}, the chip at {chip:?}");
    assert!(holds(cx, &scene, tab), "the chip waits as long as the plate is on its way");
    pass(cx, &scene, 400);
    assert!(!holds(cx, &scene, tab), "the plate is down and the chip is drawn as any chip is");
    assert!(spots(cx, scene.handle, "strip-landing").is_empty(), "and nothing of the plate is left over the strip");
    assert!(spots(cx, scene.handle, "tab-1").contains_key("tab-1"), "the chip kept its place all the time");
}

#[gpui_kit::test]
fn nothing_lands_off_the_strip_or_with_no_card_or_where_motion_is_not_wanted_and_the_chip_comes_in_as_it_did(cx: &mut TestAppContext) {
    let scene = open(cx);
    let list = lets_go(cx, &scene, 1, Some(card()), false);
    assert!(!holds(cx, &scene, list) && the_chip_fades_in(cx, &scene, list), "a drop on the list lands nothing: the chip fades in");
    let unseen = lets_go(cx, &scene, 2, None, true);
    assert!(!holds(cx, &scene, unseen) && the_chip_fades_in(cx, &scene, unseen), "no card was seen: the chip fades in");
    let still = cx.update(|cx| {
        scene.view.update(cx, |ws, _| {
            let tab = ws.tabs[1].id;
            ws.arrived = Some(tab);
            crate::widgets::still(|| ws.begin_landing(tab, Some(card()), true));
            tab
        })
    });
    assert!(!holds(cx, &scene, still) && the_chip_fades_in(cx, &scene, still), "where motion is not wanted the chip is there at once, as it was");
    pass(cx, &scene, 100);
    assert!(spots(cx, scene.handle, "strip-landing").is_empty(), "and no plate is drawn");
}

#[gpui_kit::test]
fn a_chip_that_is_gone_ends_the_landing_and_nothing_is_held_for_it(cx: &mut TestAppContext) {
    let scene = open(cx);
    let tab = lets_go(cx, &scene, 2, Some(card()), true);
    assert!(holds(cx, &scene, tab));
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            ws.tabs.remove(2);
            cx.notify();
        })
    });
    pass(cx, &scene, 100);
    pass(cx, &scene, 500);
    assert!(!holds(cx, &scene, tab), "a tab that is gone holds nothing");
    assert!(cx.update(|cx| scene.view.read(cx).landing.is_none()), "and the landing is over");
}
