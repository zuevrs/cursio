//! What a program's progress (`OSC 9;4`, `progress.rs`) does in the window, in a window of GPUI's test platform with a stand-in pane: a bar of
//! two points along the foot of the head of its pane, as long as its number says; the number in the rows that say how a tab stands (the
//! sidebar's second line and the rail); and nothing at all for a program that says none, or that said it and took it back, or has been
//! silent for thirty seconds. The window's own clock is the one a test moves by hand.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::progress::{self, Progress, State};
use crate::session::Incoming;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

const PANE: PaneId = 43;

fn at_work() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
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

/// A window with one tab of one stand-in pane.
fn one_pane(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "build", window, cx);
        ws
    })
}

/// The program of the pane says how it stands.
fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>, state: State, percent: Option<u8>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.handle_events(vec![Incoming::Progress(Progress { state, percent })], cx));
    });
}

/// The box of the pane's head and of its bar, where the last frames drew them.
fn head_and_bar(cx: &mut TestAppContext, handle: AnyWindowHandle) -> ([f32; 4], Option<[f32; 4]>) {
    let head = spots(cx, handle, "pane-head-").get(&format!("pane-head-{PANE}")).copied().expect("the head is drawn");
    let bar = spots(cx, handle, "pane-progress-").get(&crate::progress_bar::name(PANE)).copied();
    (head, bar)
}

/// What the rows of the window say of the tab: the sidebar's second line.
fn second_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).sidebar_rows(cx).remove(0).second)
}

#[gpui_kit::test]
fn a_bar_lies_along_the_foot_of_the_head_as_far_as_the_number_says_and_goes_when_the_program_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = one_pane(cx);

    // A program that says nothing has no bar.
    let (_, bar) = head_and_bar(cx, handle);
    assert_eq!(bar, None, "nothing was said");

    // 40 per cent: two points high, from the start of the head, on its foot, two fifths of it.
    say(cx, &workspace, State::Normal, Some(40));
    let (head, bar) = head_and_bar(cx, handle);
    let bar = bar.expect("a program that says its progress has a bar");
    assert_eq!(bar[3], progress::THICK, "two points: {bar:?}");
    assert!((bar[0] - head[0]).abs() <= 1.0, "it begins where the head does: {bar:?} in {head:?}");
    assert!((bar[1] + bar[3] - (head[1] + head[3])).abs() <= 1.0, "it lies on the foot of the head: {bar:?} in {head:?}");
    assert!((bar[2] - 0.4 * head[2]).abs() <= 1.0, "two fifths of the head: {bar:?} in {head:?}");

    // Said again with more, it is longer; a number past the end is the end.
    say(cx, &workspace, State::Normal, Some(90));
    let (head, bar) = head_and_bar(cx, handle);
    assert!((bar.expect("still there")[2] - 0.9 * head[2]).abs() <= 1.0);
    say(cx, &workspace, State::Normal, Some(100));
    let (head, bar) = head_and_bar(cx, handle);
    assert!((bar.expect("still there")[2] - head[2]).abs() <= 1.0, "all of it");

    // A failure and a pause keep how far it was and draw as long.
    say(cx, &workspace, State::Error, None);
    let (head, bar) = head_and_bar(cx, handle);
    assert!((bar.expect("an error still has its bar")[2] - head[2]).abs() <= 1.0);

    // The one that goes round is the short segment, and not the number.
    say(cx, &workspace, State::Indeterminate, None);
    let (head, bar) = head_and_bar(cx, handle);
    let bar = bar.expect("a program that works and cannot say how far has a segment");
    assert!((bar[2] - progress::SEGMENT * head[2]).abs() <= 1.0, "a quarter of the head: {bar:?} in {head:?}");

    // And the program takes it away.
    say(cx, &workspace, State::Remove, None);
    let (_, bar) = head_and_bar(cx, handle);
    assert_eq!(bar, None, "a remove takes the bar away");
}

#[gpui_kit::test]
fn a_bar_that_nobody_says_again_is_gone_after_thirty_seconds(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, workspace) = one_pane(cx);
    say(cx, &workspace, State::Normal, Some(10));
    assert!(head_and_bar(cx, handle).1.is_some());

    // 29 seconds on, the bar stands; it is the window that asked, not an event.
    crate::widgets::advance_clock(Duration::from_secs(29));
    assert!(head_and_bar(cx, handle).1.is_some(), "a program that went quiet is believed for a while");
    // The program says it again: thirty seconds from now.
    say(cx, &workspace, State::Normal, Some(10));
    crate::widgets::advance_clock(Duration::from_secs(29));
    assert!(head_and_bar(cx, handle).1.is_some(), "the thirty seconds began again");
    crate::widgets::advance_clock(Duration::from_secs(2));
    assert_eq!(head_and_bar(cx, handle).1, None, "a program that said nothing for thirty seconds has no bar: it was killed, perhaps");
}

#[gpui_kit::test]
fn the_rows_that_say_how_a_tab_stands_say_the_number_and_a_program_that_says_none_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = one_pane(cx);
    let key = cx.update(|cx| (workspace.read(cx).machine.clone(), PANE));
    let plain = second_line(cx, &workspace);
    assert!(!plain.contains('%'), "a program that says nothing changes nothing: {plain:?}");
    cx.update(|cx| {
        workspace.read(cx).agents(cx);
        assert_eq!(rail::progress_of(&key), None);
    });

    // A number is told before the words under the title of the tab.
    say(cx, &workspace, State::Normal, Some(42));
    assert_eq!(second_line(cx, &workspace), format!("42% \u{b7} {plain}"));
    // One that goes round has no number to tell.
    say(cx, &workspace, State::Indeterminate, None);
    assert_eq!(second_line(cx, &workspace), plain);
    say(cx, &workspace, State::Paused, Some(7));
    assert_eq!(second_line(cx, &workspace), format!("7% \u{b7} {plain}"));
    say(cx, &workspace, State::Remove, None);
    assert_eq!(second_line(cx, &workspace), plain);

    // The rail lists agents: a pane that runs one is read for its number as well.
    cx.update(|cx| workspace.read(cx).panes[&PANE].terminal.clone().update(cx, |terminal, _| terminal.status = Some(at_work())));
    say(cx, &workspace, State::Normal, Some(63));
    let before = rail::doings_version();
    cx.update(|cx| {
        assert_eq!(workspace.read(cx).agents(cx).len(), 1, "an agent is at work in the pane");
        assert_eq!(rail::progress_of(&key), Some(63));
    });
    assert_ne!(rail::doings_version(), before, "a number that is told is news to the rail");
    say(cx, &workspace, State::Indeterminate, None);
    cx.update(|cx| {
        workspace.read(cx).agents(cx);
        assert_eq!(rail::progress_of(&key), None, "a program that goes round says no number");
    });
}
