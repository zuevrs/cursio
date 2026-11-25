//! The beat of a tab's icon (`tab_bounce`, `build117` t7; b3326, his A1065a), in a window: off until asked for, a tab behind hops when its agent ends its turn or asks, and hops again
//! every three seconds while it asks (a failed turn does not hop), the tab in front and a window the person is not in never hop, a tab that is looked at or answered stops, ten tabs at once, a tab that closes in
//! the middle of its beat. The arc and the rules as numbers are `tab_bounce.rs`. A window of GPUI's test platform with stand-in panes whose agents are set as the server tells them.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::tab_bounce::{ATTENTION, REPEAT, rise};
use super::*;
use crate::config::TabsLayout;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9800;

struct Active;

impl Active {
    fn new() -> Active {
        crate::notify::pretend_active(Some(true));
        Active
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

struct Scene {
    _active: Active,
    _guard: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
}

/// A window with `count` tabs (the first in front), the layout and the switch as asked, at rest.
fn open(cx: &mut TestAppContext, on: bool, count: PaneId, layout: TabsLayout) -> Scene {
    let active = Active::new();
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for n in 0..count {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = layout;
        ws.config.tab_bounce = on;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    let scene = Scene { _active: active, _guard: guard, _clock: clock, handle, view };
    pass(cx, &scene, 600);
    scene
}

fn status(state: AgentState) -> PaneStatus {
    PaneStatus {
        state,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The agent in pane `pane` says it is in `state`, as the server tells the window (`status_changed`, which the pane's event calls).
fn says(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, was: AgentState, state: AgentState) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |ws, cx| {
            let terminal = ws.panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.status = Some(status(state)));
            ws.status_changed(pane, Some(was), window, cx);
        })
    })
    .expect("the window is open");
}

fn finishes(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    says(cx, scene, pane, AgentState::Working, AgentState::Done);
}

/// Time passes (the clock of the window's glides, which is the one a hop is told by) and a frame is drawn with what came of it.
fn pass(cx: &mut TestAppContext, scene: &Scene, millis: u64) {
    let time = Duration::from_millis(millis);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..2 {
        spots(cx, scene.handle, "tab-disc-");
    }
}

/// How high the tile of the tab at place `ix` stands, as its top edge.
fn top(cx: &mut TestAppContext, scene: &Scene, ix: usize) -> f32 {
    let name = format!("tab-disc-{ix}-0");
    let all = spots(cx, scene.handle, &name);
    all.get(&name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()))[1]
}

fn lift_of(cx: &mut TestAppContext, scene: &Scene, ix: usize) -> f32 {
    cx.update(|cx| {
        let ws = scene.view.read(cx);
        ws.tab_lift(ws.tabs[ix].id)
    })
}

fn busy(cx: &mut TestAppContext, scene: &Scene) -> bool {
    cx.update(|cx| scene.view.read(cx).sidebar.bounces.busy(crate::widgets::clock_elapsed()))
}

fn asking(cx: &mut TestAppContext, scene: &Scene) -> bool {
    cx.update(|cx| scene.view.read(cx).sidebar.bounces.any())
}

fn go_to(cx: &mut TestAppContext, scene: &Scene, ix: usize) {
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn the_switch_is_off_to_begin_with_and_with_it_off_no_icon_hops(cx: &mut TestAppContext) {
    assert!(!crate::config::Config::default().tab_bounce, "a new window has no hops");
    let scene = open(cx, false, 3, TabsLayout::Horizontal);
    let rest = top(cx, &scene, 1);
    finishes(cx, &scene, FIRST + 1);
    pass(cx, &scene, 150);
    assert_eq!(top(cx, &scene, 1), rest, "the icon stays where it is with the switch off");
    assert_eq!(lift_of(cx, &scene, 1), 0.0);
}

#[gpui_kit::test]
fn a_tab_behind_hops_when_its_agent_finishes_settles_and_hops_again_three_seconds_after(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, TabsLayout::Horizontal);
    let rest: Vec<f32> = (0..3).map(|ix| top(cx, &scene, ix)).collect();
    finishes(cx, &scene, FIRST + 1);
    pass(cx, &scene, 150);
    let up = rest[1] - top(cx, &scene, 1);
    assert!((up - rise(Duration::from_millis(150))).abs() <= 0.3, "the strip draws the icon where the beat says it is: {up} up, the beat says {}", rise(Duration::from_millis(150)));
    assert!(up > 1.0, "the icon is up: {up}");
    assert_eq!((top(cx, &scene, 0), top(cx, &scene, 2)), (rest[0], rest[2]), "the other tabs stay where they are");
    pass(cx, &scene, ATTENTION.as_millis() as u64);
    assert_eq!(top(cx, &scene, 1), rest[1], "settled when the beat is over");
    pass(cx, &scene, 1_000);
    assert_eq!(top(cx, &scene, 1), rest[1], "and still between two beats");
    // The first beat began about 0.75 s ago (the 600 ms of `open` came before it): REPEAT after it began is the second.
    pass(cx, &scene, REPEAT.as_millis() as u64 - 1_000 - ATTENTION.as_millis() as u64 + 100);
    assert!(rest[1] - top(cx, &scene, 1) > 0.5, "it hops again after three seconds: {}", rest[1] - top(cx, &scene, 1));
    pass(cx, &scene, REPEAT.as_millis() as u64);
    assert!(lift_of(cx, &scene, 1) > 0.0, "and a third time: it goes on while the tab asks");
}

#[gpui_kit::test]
fn a_tab_behind_hops_when_its_agent_asks_and_not_when_it_fails_or_goes_on_working(cx: &mut TestAppContext) {
    let scene = open(cx, true, 4, TabsLayout::Horizontal);
    let rest = top(cx, &scene, 1);
    says(cx, &scene, FIRST + 1, AgentState::Done, AgentState::Working);
    says(cx, &scene, FIRST + 2, AgentState::Working, AgentState::Error);
    pass(cx, &scene, 150);
    assert_eq!(top(cx, &scene, 1), rest, "going on with the work is no hop");
    assert_eq!(lift_of(cx, &scene, 2), 0.0, "a failed turn does not hop");
    says(cx, &scene, FIRST + 3, AgentState::Working, AgentState::Waiting);
    pass(cx, &scene, 150);
    assert!(lift_of(cx, &scene, 3) > 1.0, "an ask hops: {}", lift_of(cx, &scene, 3));
}

#[gpui_kit::test]
fn the_tab_in_front_never_hops(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, TabsLayout::Horizontal);
    let rest = top(cx, &scene, 0);
    finishes(cx, &scene, FIRST);
    pass(cx, &scene, 150);
    assert_eq!(top(cx, &scene, 0), rest, "the person is looking at it");
    assert_eq!(lift_of(cx, &scene, 0), 0.0);
}

#[gpui_kit::test]
fn a_tab_stops_hopping_once_it_is_looked_at(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, TabsLayout::Horizontal);
    finishes(cx, &scene, FIRST + 1);
    pass(cx, &scene, 150);
    assert!(lift_of(cx, &scene, 1) > 1.0, "it hops while nobody looks");
    go_to(cx, &scene, 1);
    pass(cx, &scene, 10);
    assert_eq!(lift_of(cx, &scene, 1), 0.0, "the tab in front does not hop");
    go_to(cx, &scene, 0);
    pass(cx, &scene, ATTENTION.as_millis() as u64);
    pass(cx, &scene, REPEAT.as_millis() as u64);
    assert_eq!(lift_of(cx, &scene, 1), 0.0, "it was looked at: no beat three seconds after, when it is behind again");
    assert!(!asking(cx, &scene), "and the window keeps nothing of it");
}

#[gpui_kit::test]
fn a_tab_that_is_answered_hops_no_more(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, TabsLayout::Horizontal);
    says(cx, &scene, FIRST + 2, AgentState::Working, AgentState::Waiting);
    pass(cx, &scene, 150);
    assert!(lift_of(cx, &scene, 2) > 1.0, "an ask hops");
    // The person answers in the pane without going to the tab: the agent works again.
    says(cx, &scene, FIRST + 2, AgentState::Waiting, AgentState::Working);
    pass(cx, &scene, ATTENTION.as_millis() as u64);
    pass(cx, &scene, REPEAT.as_millis() as u64);
    assert_eq!(lift_of(cx, &scene, 2), 0.0, "it asks nothing now, so the next beat does not come");
}

#[gpui_kit::test]
fn a_window_the_person_is_not_in_does_not_hop_and_does_not_hop_late(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, TabsLayout::Horizontal);
    crate::notify::pretend_active(Some(false));
    finishes(cx, &scene, FIRST + 1);
    crate::notify::pretend_active(Some(true));
    pass(cx, &scene, 150);
    assert_eq!(lift_of(cx, &scene, 1), 0.0, "nobody saw it: no hop when they come back");
    assert!(!busy(cx, &scene), "and no frames are asked for");
}

#[gpui_kit::test]
fn ten_tabs_that_finish_at_once_all_hop_and_the_frames_stop_when_they_settle(cx: &mut TestAppContext) {
    let scene = open(cx, true, 11, TabsLayout::Horizontal);
    for n in 1..11 {
        finishes(cx, &scene, FIRST + n);
    }
    pass(cx, &scene, 150);
    for ix in 1..11 {
        assert!(lift_of(cx, &scene, ix) > 1.0, "tab {ix} is up: {}", lift_of(cx, &scene, ix));
    }
    assert_eq!(lift_of(cx, &scene, 0), 0.0);
    assert!(busy(cx, &scene), "frames are asked for while they hop");
    pass(cx, &scene, ATTENTION.as_millis() as u64);
    assert!(!busy(cx, &scene), "and not between two beats");
}

#[gpui_kit::test]
fn a_tab_that_closes_while_it_hops_leaves_nothing_behind(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, TabsLayout::Horizontal);
    finishes(cx, &scene, FIRST + 1);
    pass(cx, &scene, 100);
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            ws.tabs.remove(1);
            cx.notify();
        })
    });
    pass(cx, &scene, 100);
    assert_eq!((lift_of(cx, &scene, 0), lift_of(cx, &scene, 1)), (0.0, 0.0), "the two tabs that are left stand still");
    pass(cx, &scene, ATTENTION.as_millis() as u64);
    assert!(!busy(cx, &scene), "and the beat that was in the air has ended with its tab");
    assert!(!asking(cx, &scene), "which is forgotten after it");
}

#[gpui_kit::test]
fn the_list_at_the_side_hops_the_icon_of_its_row_too_and_draws_with_no_strip(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, TabsLayout::Vertical);
    assert!(spots(cx, scene.handle, "tab-strip").is_empty(), "the vertical layout has no strip");
    finishes(cx, &scene, FIRST + 2);
    pass(cx, &scene, 150);
    assert!(lift_of(cx, &scene, 2) > 1.0, "the tab's hop is the same in the list: {}", lift_of(cx, &scene, 2));
    assert_eq!(spots(cx, scene.handle, "side-tab-").len(), 3, "three rows are drawn while it hops");
    pass(cx, &scene, ATTENTION.as_millis() as u64);
    assert_eq!(lift_of(cx, &scene, 2), 0.0, "settled between two beats");
}

#[gpui_kit::test]
fn turning_the_switch_off_in_the_middle_of_a_hop_ends_it_at_once(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3, TabsLayout::Horizontal);
    let rest = top(cx, &scene, 1);
    finishes(cx, &scene, FIRST + 1);
    pass(cx, &scene, 100);
    assert!(rest - top(cx, &scene, 1) > 1.0, "it is in the air");
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            let off = crate::config::Config { tab_bounce: false, ..ws.config.clone() };
            ws.apply_config(&off, cx);
        })
    });
    pass(cx, &scene, 10);
    assert_eq!(top(cx, &scene, 1), rest, "no icon is left up");
    pass(cx, &scene, REPEAT.as_millis() as u64);
    assert_eq!(top(cx, &scene, 1), rest, "and none comes back three seconds after");
}
