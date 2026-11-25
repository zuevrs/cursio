//! The pane with a state in front of a tab's stack (`tab_stack::promote`, b3329, his A1065a; Rex Beta's way): the pane whose program waits for the person, has failed, stopped at a
//! limit or ended while nobody looked comes to the front of the stack of cards, in the strip, and the one dot of how the tab stands sits on it; a pane at work never does, and where no
//! pane has a state the pane that names the tab stays in front as it was. The order is a pure function, and a window says which card the strip puts in front by what a press on the
//! front card brings the keyboard to.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, window};
use super::tab_stack::promote;
use super::*;
use crate::config::TabsLayout;
use crate::rail::Look;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn badge(pane: PaneId, look: Look, unseen: bool, limit: bool) -> Badge {
    Badge { pane, face: widgets::Face::Initials("ab".to_string()), tint: widgets::Tint::from(0x336699), look, unseen, limit, said: String::new() }
}

fn order(badges: &[Badge]) -> Vec<PaneId> {
    badges.iter().map(|badge| badge.pane).collect()
}

#[test]
fn a_pane_that_waits_for_the_person_comes_to_the_front_and_the_others_keep_their_order() {
    let mut badges = vec![badge(1, Look::Idle, false, false), badge(2, Look::Idle, false, false), badge(3, Look::Waiting, false, false), badge(4, Look::Idle, false, false)];
    promote(&mut badges);
    assert_eq!(order(&badges), vec![3, 1, 2, 4]);
}

#[test]
fn a_pane_that_failed_or_stopped_at_a_limit_or_ended_unseen_comes_to_the_front_too() {
    for (look, unseen, limit) in [(Look::Error, false, false), (Look::Error, false, true), (Look::Done, true, false)] {
        let mut badges = vec![badge(1, Look::Idle, false, false), badge(2, look, unseen, limit)];
        promote(&mut badges);
        assert_eq!(order(&badges), vec![2, 1], "{look:?} unseen {unseen} limit {limit}");
    }
}

#[test]
fn the_pane_that_wants_a_look_most_is_the_one_in_front_when_more_than_one_has_a_state() {
    // A pane that waits is before one that failed, which is before one that ended unseen.
    let mut badges = vec![badge(1, Look::Done, true, false), badge(2, Look::Error, false, false), badge(3, Look::Waiting, false, false)];
    promote(&mut badges);
    assert_eq!(order(&badges), vec![3, 1, 2], "the pane that waits is in front, the others as they were");
    let mut badges = vec![badge(1, Look::Done, true, false), badge(2, Look::Error, false, false)];
    promote(&mut badges);
    assert_eq!(order(&badges), vec![2, 1]);
}

#[test]
fn a_pane_at_work_never_comes_to_the_front_and_one_that_finished_and_was_looked_at_is_no_state() {
    let mut badges = vec![badge(1, Look::Idle, false, false), badge(2, Look::Working, false, false)];
    promote(&mut badges);
    assert_eq!(order(&badges), vec![1, 2], "work is told by the sign and the stack stands still for it");
    let mut badges = vec![badge(1, Look::Idle, false, false), badge(2, Look::Done, false, false)];
    promote(&mut badges);
    assert_eq!(order(&badges), vec![1, 2], "an end that was seen asks nothing");
    // A pane at work and a pane that waits: the one that waits.
    let mut badges = vec![badge(1, Look::Working, false, false), badge(2, Look::Waiting, false, false)];
    promote(&mut badges);
    assert_eq!(order(&badges), vec![2, 1]);
}

#[test]
fn one_pane_and_a_pane_already_in_front_are_left_as_they_are() {
    let mut one = vec![badge(1, Look::Waiting, false, false)];
    promote(&mut one);
    assert_eq!(order(&one), vec![1]);
    let mut front = vec![badge(1, Look::Waiting, false, false), badge(2, Look::Error, false, false), badge(3, Look::Idle, false, false)];
    promote(&mut front);
    assert_eq!(order(&front), vec![1, 2, 3]);
    promote(&mut []);
}

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9950;

struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
}

/// A window with a tab of one pane in front and the tab of two panes behind it, in the strip, the pane with the keyboard in the second tab being its first.
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST], "tab 0", window, cx);
        tab_of(&mut ws, &[FIRST + 1, FIRST + 2], "tab 1", window, cx);
        ws.active = 0;
        ws.config.tabs = TabsLayout::Horizontal;
        ws.tabs[1].focused = FIRST + 1;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    Scene { _guard: guard, handle, view }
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

/// The agent in `pane` stands in `state`, its end not looked at where `unseen`; the keyboard goes back to the first pane of the second tab and the first tab is in front.
fn set(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, state: AgentState, unseen: bool) {
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            let terminal = ws.panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.status = Some(status(state)));
            ws.panes.get_mut(&pane).expect("the pane is there").attention = unseen;
            ws.tabs[1].focused = FIRST + 1;
            ws.active = 0;
            cx.notify();
        })
    });
    cx.update_window(scene.handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pane that a press on the card in front of the second tab's stack brings the keyboard to: it says which pane the strip put in front.
fn front_of_second(cx: &mut TestAppContext, scene: &Scene) -> PaneId {
    click(cx, scene.handle, "tab-disc-", "tab-disc-1-0");
    cx.read(|cx| scene.view.read(cx).tabs[1].focused)
}

#[gpui_kit::test]
fn the_strip_puts_the_pane_that_wants_a_look_in_front_and_leaves_the_pane_with_the_keyboard_in_front_where_none_does(cx: &mut TestAppContext) {
    let scene = open(cx);
    assert_eq!(front_of_second(cx, &scene), FIRST + 1, "nothing is said: the pane with the keyboard stands in front");

    set(cx, &scene, FIRST + 2, AgentState::Working, false);
    assert_eq!(front_of_second(cx, &scene), FIRST + 1, "work is no reason to change the stack");

    set(cx, &scene, FIRST + 2, AgentState::Waiting, false);
    assert_eq!(front_of_second(cx, &scene), FIRST + 2, "a pane that waits for the person comes to the front");

    set(cx, &scene, FIRST + 2, AgentState::Error, true);
    assert_eq!(front_of_second(cx, &scene), FIRST + 2, "so does one that failed and was not looked at");

    set(cx, &scene, FIRST + 2, AgentState::Error, false);
    assert_eq!(front_of_second(cx, &scene), FIRST + 1, "a failure that was looked at is over, as far as a tab goes (`badges_as`): the stack is as it was");

    set(cx, &scene, FIRST + 2, AgentState::Done, true);
    assert_eq!(front_of_second(cx, &scene), FIRST + 2, "and one that ended while nobody looked");

    set(cx, &scene, FIRST + 2, AgentState::Done, false);
    assert_eq!(front_of_second(cx, &scene), FIRST + 1, "an end that was seen is no state: the stack is as it was");
}
