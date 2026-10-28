//! The ring of a pane whose agent ended out of sight, in a window on the motion clock that a test pins (`pane_ring.rs`, item m2 of `build74_pane_motion`):
//! which panes have one (an agent that asked, failed or finished without being looked at, and no other), when it is drawn and how long it fades, where
//! it lies in a split that is moving and under a zoom, that a press goes through it, and what a run that wants no motion gets.
//! GPUI's test window on the test clock; the panes are stand-ins that the server does not know (nothing is spawned).

use super::door_tests::{quiet_workspace, tab_of};
use super::pane_ring::{FADE, Shape, last_frame};
use super::popover_kit::{click_at, spots, window};
use super::*;
use crate::mark::Status;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, [f32; 4]>;

/// The panes of the tests. Their numbers are far from the small ones that a new pane is given by the test server, which a stand-in pane must not share.
const A: PaneId = 101;
const B: PaneId = 102;
const C: PaneId = 103;
const D: PaneId = 104;
const E: PaneId = 105;
const F: PaneId = 106;

/// What a script says with `active yes`: the window is in front, so that a pane that has the keyboard is one that is looked at, and what rang in
/// it is seen. It is given back when the test ends.
struct Front;

impl Front {
    fn window() -> Self {
        crate::notify::pretend_active(Some(true));
        Front
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// The tabs, each a row of the panes `ids`; the first of each has the keyboard.
fn open(cx: &mut TestAppContext, tabs: &[&[PaneId]]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (ix, ids) in tabs.iter().enumerate() {
            tab_of(&mut ws, ids, &format!("tab {ix}"), window, cx);
        }
        // A stand-in pane is made as one that rang: these tests say which of them did.
        for pane in ws.panes.values_mut() {
            pane.attention = false;
        }
        ws
    })
}

/// The motion clock is pinned in a test: it moves only by this (and the executor's with it).
fn pass(cx: &mut TestAppContext, millis: u64) {
    let time = Duration::from_millis(millis);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// What an agent that ended its turn with `state` says, and a bell that nobody has seen.
fn end_of_a_turn(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, state: AgentState) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let status = PaneStatus {
                state,
                message: Some("Finished".to_string()),
                serial: 1,
                task: Some("Write the tests".to_string()),
                activity: None,
                agent: Some("Claude Code".to_string()),
                subagents: Vec::new(),
                session: Some(format!("ring-{pane}")),
                doing: None,
            };
            let pane = ws.panes.get_mut(&pane).expect("a pane of the window");
            pane.terminal.update(cx, |terminal, _| terminal.status = Some(status));
            pane.attention = true;
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// A shell that rang: it has no status, and it is no agent.
fn a_bell(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.panes.get_mut(&pane).expect("a pane of the window").attention = true;
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The rings that a frame draws, as the names that the scripts know them by.
fn rings(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    spots(cx, handle, "pane-done-ring-")
}

fn the_ring(rings: &Boxes, pane: PaneId) -> [f32; 4] {
    *rings.get(&format!("pane-done-ring-{pane}")).unwrap_or_else(|| panic!("the pane {pane} has a ring: {rings:?}"))
}

fn has_ring(rings: &Boxes, pane: PaneId) -> bool {
    rings.contains_key(&format!("pane-done-ring-{pane}"))
}

/// Where the tree puts a pane now.
fn place(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Rect {
    cx.update(|cx| view.read(cx).layout.rect_of(pane)).unwrap_or_else(|| panic!("the pane {pane} is drawn"))
}

/// How far round each ring is and how clear, as a frame that is drawn now draws it, at the moment the motion clock is at.
fn looks(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<Shape> {
    let _ = rings(cx, handle);
    last_frame()
}

fn shape_of(shapes: &[Shape], pane: PaneId) -> Shape {
    shapes.iter().copied().find(|shape| shape.pane == pane).unwrap_or_else(|| panic!("the pane {pane} has a ring: {shapes:?}"))
}

/// The keyboard goes to `pane`, and the frame that sees it is drawn at once: the pane's flag is cleared, and the ring begins to go, in it.
fn focus(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_pane(pane, window, cx))).expect("the window is open");
    cx.run_until_parked();
    let _ = rings(cx, handle);
}

fn focused(cx: &mut TestAppContext, view: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| view.read(cx).tabs[view.read(cx).active].focused)
}

fn has_the_flag(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| view.read(cx).panes[&pane].attention)
}

fn go_to_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The key, the menu and the palette all come to `Workspace::split`. The panes that it makes are not known to the test server, and are told so.
fn split(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, axis: Axis) -> PaneId {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.split(axis, window, cx);
            let leaves = ws.tabs[ws.active].root.leaves();
            for &id in &leaves {
                ws.session.unregister(id);
            }
            ws.tabs[ws.active].focused
        })
    })
    .expect("the window is open")
}

fn close(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.request_close_pane(pane, false, window, cx))).expect("the window is open");
}

fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.5)
}

fn as_rect(rect: Rect) -> [f32; 4] {
    [rect.x, rect.y, rect.w, rect.h]
}

struct LessMotion;

impl LessMotion {
    fn asked(cx: &mut TestAppContext) -> Self {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
        LessMotion
    }

    fn given_back(self, cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.set_reduce_motion(false);
            crate::widgets::follow_the_system(cx);
        });
    }
}

#[gpui_kit::test]
fn an_agent_that_finished_in_a_pane_without_the_keyboard_has_a_ring_round_its_pane_and_the_pane_with_the_keyboard_has_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    assert!(rings(cx, handle).is_empty(), "nothing ended: no ring");
    end_of_a_turn(cx, &view, B, AgentState::Done);
    let begun = rings(cx, handle);
    assert!(has_ring(&begun, B), "the ring is there on the first frame after the end: {begun:?}");
    assert!(!has_ring(&begun, A), "the pane that has the keyboard has none: {begun:?}");
    pass(cx, 900);
    let drawn = rings(cx, handle);
    assert_eq!(drawn.len(), 1, "one ring: {drawn:?}");
    let at = place(cx, &view, B);
    assert!(near(the_ring(&drawn, B), as_rect(at)), "it lies on the pane's own rectangle: {:?} of {at:?}", the_ring(&drawn, B));
    let shape = shape_of(&looks(cx, handle), B);
    assert_eq!((shape.status, shape.drawn, shape.clear), (Status::Unseen, 1.0, 1.0), "drawn whole, in the dot's mark for a turn that ended and was not seen");
    assert!(has_the_flag(cx, &view, B), "the tab's unseen mark is not touched: the pane still has the flag that it is drawn from");
    assert_eq!(focused(cx, &view), A, "the keyboard stayed where it was");
}

#[gpui_kit::test]
fn a_ring_draws_itself_in_from_nothing_over_the_draw_time_and_then_stands_still(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    end_of_a_turn(cx, &view, B, AgentState::Done);
    let mut seen = Vec::new();
    for at in [0u64, 200, 200, 200, 200, 800, 3_000] {
        pass(cx, at);
        seen.push(shape_of(&looks(cx, handle), B).drawn);
    }
    assert_eq!(seen[0], 0.0, "nothing is drawn on the frame that the ring comes: {seen:?}");
    assert!(seen[1..5].windows(2).all(|pair| pair[1] > pair[0]), "then it draws further at 200, 400, 600 and 800 ms: {seen:?}");
    assert!(seen[1] > 0.5 && seen[2] > 0.9, "most of the way round by half the time, as the out curve goes: {seen:?}");
    assert_eq!(seen[4], 1.0, "whole at the end of the draw time: {seen:?}");
    assert_eq!(&seen[5..], &[1.0, 1.0], "and it stands, whole: {seen:?}");
}

#[gpui_kit::test]
fn an_agent_that_asked_one_that_failed_and_one_that_finished_each_has_a_ring_in_the_mark_of_its_dot_and_one_at_work_a_shell_and_one_seen_have_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B, C, D, E, F]]);
    end_of_a_turn(cx, &view, B, AgentState::Waiting);
    end_of_a_turn(cx, &view, C, AgentState::Error);
    end_of_a_turn(cx, &view, D, AgentState::Done);
    end_of_a_turn(cx, &view, E, AgentState::Working);
    a_bell(cx, &view, F);
    pass(cx, 900);
    let drawn = rings(cx, handle);
    for pane in [B, C, D] {
        assert!(has_ring(&drawn, pane), "the pane {pane} ended its turn out of sight: {drawn:?}");
    }
    for (pane, why) in [(A, "it has the keyboard"), (E, "it is at work, which is no end"), (F, "a shell that rang is no agent that finished")] {
        assert!(!has_ring(&drawn, pane), "the pane {pane} has no ring: {why}: {drawn:?}");
    }
    let shapes = looks(cx, handle);
    assert_eq!(
        (shape_of(&shapes, B).status, shape_of(&shapes, C).status, shape_of(&shapes, D).status),
        (Status::Needs, Status::Failed, Status::Unseen),
        "waiting, danger and done: the mark that the rail gives each"
    );
    // One that was looked at has no flag, and no ring once it has faded: an agent that ended and was seen.
    cx.update(|cx| view.update(cx, |ws, _| ws.panes.get_mut(&D).expect("a pane").attention = false));
    let _ = rings(cx, handle);
    pass(cx, 400);
    let after = rings(cx, handle);
    assert!(!has_ring(&after, D) && has_ring(&after, B) && has_ring(&after, C), "D was seen and its ring is gone, the others stay: {after:?}");
}

#[gpui_kit::test]
fn the_ring_goes_in_a_short_fade_when_the_pane_gets_the_keyboard(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    end_of_a_turn(cx, &view, B, AgentState::Waiting);
    assert!(has_ring(&rings(cx, handle), B), "the ring is there on the first frame");
    pass(cx, 900);
    assert!(has_ring(&rings(cx, handle), B));
    focus(cx, handle, &view, B);
    let first = shape_of(&looks(cx, handle), B);
    assert_eq!((first.drawn, first.clear), (1.0, 1.0), "the fade begins from the whole ring, on the frame after the pane has the keyboard");
    assert!(!has_the_flag(cx, &view, B), "what the tab's unseen mark is drawn from is cleared at once: the person sees it");
    pass(cx, FADE.as_millis() as u64 / 2);
    let half = shape_of(&looks(cx, handle), B);
    assert!(half.clear > 0.2 && half.clear < 0.8 && half.drawn == 1.0, "half way it is half clear and still whole: {half:?}");
    assert!(has_ring(&rings(cx, handle), B), "and it is drawn");
    pass(cx, FADE.as_millis() as u64);
    assert!(!has_ring(&rings(cx, handle), B), "after the fade it is gone");
    pass(cx, 5_000);
    assert!(rings(cx, handle).is_empty(), "and it does not come back");
}

#[gpui_kit::test]
fn a_ring_that_is_half_drawn_when_the_pane_is_looked_at_fades_where_it_was(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    end_of_a_turn(cx, &view, B, AgentState::Error);
    let _ = looks(cx, handle);
    pass(cx, 120);
    let reached = shape_of(&looks(cx, handle), B).drawn;
    assert!(reached > 0.1 && reached < 1.0, "{reached}");
    focus(cx, handle, &view, B);
    pass(cx, 30);
    let fading = shape_of(&looks(cx, handle), B);
    assert!((fading.drawn - reached).abs() < 0.2 && fading.drawn < 1.0, "it does not go on round: {fading:?} from {reached}");
    assert!(fading.clear < 1.0 && fading.clear > 0.0, "{fading:?}");
}

#[gpui_kit::test]
fn the_pane_that_the_person_comes_to_with_the_keyboard_in_it_has_no_ring_and_one_beside_it_that_ended_has_its_ring_drawn_in_then(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A], &[B, C]]);
    end_of_a_turn(cx, &view, B, AgentState::Done);
    end_of_a_turn(cx, &view, C, AgentState::Done);
    assert!(rings(cx, handle).is_empty(), "the panes of the other tab are not in view: no ring is drawn");
    pass(cx, 5_000);
    go_to_tab(cx, handle, &view, 1);
    let at_the_door = rings(cx, handle);
    assert!(!has_ring(&at_the_door, B), "B has the keyboard of its tab: the person comes to it and sees the end, so it has no ring: {at_the_door:?}");
    assert!(has_ring(&at_the_door, C), "C does not: its ring is there, {at_the_door:?}");
    assert_eq!(shape_of(&looks(cx, handle), C).drawn, 0.0, "and begins to draw itself now, not when it ended five seconds ago");
    pass(cx, 900);
    assert_eq!(shape_of(&looks(cx, handle), C).drawn, 1.0);
    assert!(!has_ring(&rings(cx, handle), B));
}

#[gpui_kit::test]
fn a_press_on_the_ring_is_a_press_on_the_pane_under_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    end_of_a_turn(cx, &view, B, AgentState::Done);
    let _ = rings(cx, handle);
    pass(cx, 900);
    let ring = the_ring(&rings(cx, handle), B);
    let heads = spots(cx, handle, "pane-head-");
    let head = *heads.get(&format!("pane-head-{B}")).expect("the head of the pane is drawn");
    assert!(head[0] - ring[0] < 2.0 && head[0] - ring[0] > -2.0, "the head begins where the pane does, under the line: {head:?} {ring:?}");
    assert_eq!(focused(cx, &view), A);
    // The point is on the line itself: a point and a half in from the pane's own edge.
    click_at(cx, handle, ring[0] + 1.5, head[1] + head[3] / 2.0);
    assert_eq!(focused(cx, &view), B, "the press went through the ring to the head under it: the pane has the keyboard");
}

#[gpui_kit::test]
fn the_ring_of_a_pane_in_a_split_that_moves_goes_with_its_box_and_is_the_pane_when_it_is_over(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B, C]]);
    end_of_a_turn(cx, &view, C, AgentState::Done);
    let _ = rings(cx, handle);
    pass(cx, 900);
    let before = the_ring(&rings(cx, handle), C);
    assert!(near(before, as_rect(place(cx, &view, C))), "at rest: {before:?}");
    close(cx, handle, &view, A);
    let begun = spots(cx, handle, "pane-");
    let (ring, moving) = (
        the_ring(&rings(cx, handle), C),
        begun.get(&format!("pane-motion-{C}")).copied().unwrap_or_else(|| panic!("the pane is in a box on its way: {begun:?} (the tree puts it at {:?})", place(cx, &view, C))),
    );
    assert!(near(ring, moving) && near(ring, before), "on the frame after the close the ring lies where the pane's box is, and that is where it was: {ring:?} {moving:?} {before:?}");
    pass(cx, 100);
    let moving = spots(cx, handle, "pane-motion-").get(&format!("pane-motion-{C}")).copied().expect("the pane is in its box");
    let ring = the_ring(&rings(cx, handle), C);
    assert!(near(ring, moving), "half way the ring is on the box: {ring:?} {moving:?}");
    assert!(ring[2] > before[2] + 1.0, "and the box has grown: {ring:?} from {before:?}");
    pass(cx, 150);
    let after = the_ring(&rings(cx, handle), C);
    assert!(near(after, as_rect(place(cx, &view, C))), "when it is over the ring is on the pane: {after:?}");
    assert_eq!(shape_of(&looks(cx, handle), C).drawn, 1.0, "and it did not draw itself again on the way");
}

#[gpui_kit::test]
fn a_zoom_hides_the_ring_of_the_pane_it_hides_and_waits_with_the_pane_it_moves_and_the_ring_is_whole_after(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    end_of_a_turn(cx, &view, B, AgentState::Waiting);
    let _ = rings(cx, handle);
    pass(cx, 900);
    assert!(has_ring(&rings(cx, handle), B));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_zoom(A, window, cx))).expect("the window is open");
    pass(cx, 400);
    assert!(!has_ring(&rings(cx, handle), B), "the pane that the zoom hides is not drawn, and has no ring");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_zoom(A, window, cx))).expect("the window is open");
    let coming_back = rings(cx, handle);
    assert!(!has_ring(&coming_back, B), "while the zoom moves the pane back it waits: {coming_back:?}");
    // The zoom's run is timed on the motion clock that this test pins (it was the wall's, and this test slept for it in real time, and failed
    // alone where the first frame after the toggle was drawn later than the zoom is long): it is over when the clock has moved by its length.
    pass(cx, 400);
    let back = rings(cx, handle);
    assert!(has_ring(&back, B) && near(the_ring(&back, B), as_rect(place(cx, &view, B))), "and when it has come the ring is round it: {back:?}");
    assert_eq!(shape_of(&looks(cx, handle), B).drawn, 1.0, "whole, as it was: it is not drawn again");
}

#[gpui_kit::test]
fn a_zoom_that_is_drawn_late_is_timed_by_the_motion_clock_and_never_by_the_wall(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    end_of_a_turn(cx, &view, B, AgentState::Waiting);
    let _ = rings(cx, handle);
    pass(cx, 900);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_zoom(A, window, cx))).expect("the window is open");
    pass(cx, 400);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_zoom(A, window, cx))).expect("the window is open");
    assert!(!has_ring(&rings(cx, handle), B), "the first frame after the zoom is put back: the pane waits");
    // A machine that is slow, or a process that is cold, draws the next frame late: more than the zoom's whole time goes by on the wall and not
    // a moment on the motion clock, so the zoom is still on and the pane still waits.
    std::thread::sleep(super::zoom::ZOOM_TIME + Duration::from_millis(60));
    let late = rings(cx, handle);
    assert!(!has_ring(&late, B), "the motion clock has not moved, so the zoom has not gone on: {late:?}");
    pass(cx, 400);
    let back = rings(cx, handle);
    assert!(has_ring(&back, B), "and once the motion clock has moved by the zoom's time the ring is round the pane: {back:?}");
}

#[gpui_kit::test]
fn a_window_that_is_made_narrow_keeps_a_ring_round_each_pane_at_its_size(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    end_of_a_turn(cx, &view, B, AgentState::Done);
    let _ = rings(cx, handle);
    pass(cx, 900);
    cx.simulate_window_resize(handle, gpui_kit::size(gpui_kit::px(410.0), gpui_kit::px(700.0)));
    cx.run_until_parked();
    pass(cx, 400);
    let narrow = rings(cx, handle);
    let at = place(cx, &view, B);
    assert!(near(the_ring(&narrow, B), as_rect(at)), "the ring is the pane's rectangle at 410 points: {:?} of {at:?}", the_ring(&narrow, B));
    assert!(at.w < 410.0, "{at:?}");
}

#[gpui_kit::test]
fn with_less_motion_asked_for_the_ring_is_whole_when_it_comes_and_gone_when_the_pane_is_seen(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    // The system's word for less motion is the process's: it is asked for only once this test holds the window lock, so that no other window test is
    // drawn while it is on.
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    let less = LessMotion::asked(cx);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        end_of_a_turn(cx, &view, B, AgentState::Done);
        let first = shape_of(&looks(cx, handle), B);
        assert_eq!((first.drawn, first.clear), (1.0, 1.0), "whole on the first frame, with no time passed");
        assert!(has_ring(&rings(cx, handle), B));
        focus(cx, handle, &view, B);
        assert!(!has_ring(&rings(cx, handle), B), "gone on the first frame after the pane has the keyboard, with no fade");
    }));
    less.given_back(cx);
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

#[gpui_kit::test]
fn a_pane_that_closes_takes_its_ring_with_it_and_a_new_pane_has_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _front = Front::window();
    let (_guard, handle, view) = open(cx, &[&[A, B]]);
    end_of_a_turn(cx, &view, B, AgentState::Done);
    let _ = rings(cx, handle);
    pass(cx, 900);
    assert!(has_ring(&rings(cx, handle), B));
    close(cx, handle, &view, B);
    pass(cx, 400);
    assert!(rings(cx, handle).is_empty(), "the pane is gone, and the ring with it: {:?}", rings(cx, handle));
    let new = split(cx, handle, &view, Axis::Columns);
    pass(cx, 400);
    assert!(!has_ring(&rings(cx, handle), new), "a pane that was just made has ended nothing");
}
