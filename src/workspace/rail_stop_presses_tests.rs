//! The window's Stop of a Terminal agent (`Workspace::interrupt_pane`: behind the rail's Stop, the family bar's and the Board's red `Stop`).
//! OpenCode only arms on its first Escape and stops on a second 0.4 s later (found with a real OpenCode 1.19.0), so its pane is pressed
//! Escape at once and Escape again a gap after, each a write of its own; every other agent is pressed once. The windows are of GPUI's test
//! platform with plain panes (no program starts); the clock is the executor's and is moved by hand, so that nothing here sleeps.

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::window;
use super::*;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

const ESC: &[u8] = b"\x1b";

fn at_work(agent: &str) -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: Some("Running tests".to_string()),
        serial: 1,
        task: Some("Check the stop".to_string()),
        activity: None,
        agent: Some(agent.to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// A window with a tab for each of `panes`, the first is pane 1: the program in front of its terminal, and the name its hooks gave if it
/// said one (so it is at work, as an agent that has begun a turn is).
fn window_of(cx: &mut TestAppContext, panes: &[(&str, Option<&str>)]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let panes: Vec<(String, Option<String>)> = panes.iter().map(|(program, said)| (program.to_string(), said.map(str::to_string))).collect();
    let opened = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (at, (program, said)) in panes.iter().enumerate() {
            let id = at as PaneId + 1;
            tab_of(&mut ws, &[id], &format!("agent {id}"), window, cx);
            ws.panes[&id].terminal.update(cx, |term, _| {
                term.process = Some(program.clone());
                term.status = said.as_deref().map(at_work);
            });
        }
        ws
    });
    // What an earlier test left in the logs is not this one's.
    let _ = (take_interrupted_bytes(), take_later_bytes());
    opened
}

fn stop(cx: &mut TestAppContext, (_, handle, workspace): &(crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>), pane: PaneId) {
    cx.update_window(*handle, |_, _, cx| workspace.update(cx, |ws, cx| ws.interrupt_pane(pane, cx))).unwrap();
}

/// The task that presses the later keys starts its timer when it is first polled, so it is let run before the clock moves.
fn wait(cx: &mut TestAppContext, by: Duration) {
    cx.run_until_parked();
    cx.executor().advance_clock(by);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn an_opencode_is_pressed_escape_at_once_and_escape_again_a_gap_later_each_a_write_of_its_own(cx: &mut TestAppContext) {
    let opened = window_of(cx, &[("opencode", None)]);
    stop(cx, &opened, 1);
    assert_eq!(take_interrupted_bytes(), vec![(1, ESC.to_vec())], "the first Escape goes with the press");
    wait(cx, Duration::from_millis(399));
    assert!(take_later_bytes().is_empty(), "the second does not come before the gap that the real OpenCode needed");
    wait(cx, Duration::from_millis(2));
    assert_eq!(take_later_bytes(), vec![(1, ESC.to_vec())], "the second is an Escape of its own, 0.4 s after the first");
    wait(cx, Duration::from_secs(5));
    assert!(take_later_bytes().is_empty() && take_interrupted_bytes().is_empty(), "two presses and no third");
}

#[gpui_kit::test]
fn an_opencode_behind_a_runtime_is_known_by_what_its_hooks_said(cx: &mut TestAppContext) {
    let opened = window_of(cx, &[("node", Some("opencode"))]);
    stop(cx, &opened, 1);
    assert_eq!(take_interrupted_bytes(), vec![(1, ESC.to_vec())]);
    wait(cx, Duration::from_millis(401));
    assert_eq!(take_later_bytes(), vec![(1, ESC.to_vec())], "its word found its card");
}

#[gpui_kit::test]
fn every_other_agent_is_pressed_escape_once_and_never_again(cx: &mut TestAppContext) {
    let agents = ["claude", "codex", "omp", "pi", "cursor-agent", "gemini", "grok", "dsh"];
    let opened = window_of(cx, &agents.map(|agent| (agent, Some(agent))));
    for at in 0..agents.len() {
        stop(cx, &opened, at as PaneId + 1);
    }
    let sent = take_interrupted_bytes();
    assert_eq!(sent, (0..agents.len()).map(|at| (at as PaneId + 1, ESC.to_vec())).collect::<Vec<_>>(), "one Escape for each, at once");
    wait(cx, Duration::from_secs(5));
    assert!(take_later_bytes().is_empty(), "and nothing a gap after it for any of them");
}

#[gpui_kit::test]
fn the_program_in_front_is_the_agent_not_the_word_an_earlier_one_left(cx: &mut TestAppContext) {
    // Claude Code is in front of this terminal now, whatever an OpenCode that ran in it said before.
    let opened = window_of(cx, &[("claude", Some("opencode"))]);
    stop(cx, &opened, 1);
    wait(cx, Duration::from_secs(5));
    assert_eq!(take_interrupted_bytes(), vec![(1, ESC.to_vec())]);
    assert!(take_later_bytes().is_empty());
}

#[gpui_kit::test]
fn a_pane_that_was_closed_between_the_presses_is_left_alone(cx: &mut TestAppContext) {
    let opened = window_of(cx, &[("opencode", None), ("opencode", None)]);
    stop(cx, &opened, 1);
    assert_eq!(take_interrupted_bytes(), vec![(1, ESC.to_vec())]);
    cx.update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| ws.close_pane_by_id(1, window, cx))).unwrap();
    wait(cx, Duration::from_secs(2));
    assert!(take_later_bytes().is_empty(), "a pane that is gone is pressed no more, and nothing panics");
    // The window goes on: the other pane is stopped as before.
    stop(cx, &opened, 2);
    wait(cx, Duration::from_millis(401));
    assert_eq!(take_interrupted_bytes(), vec![(2, ESC.to_vec())]);
    assert_eq!(take_later_bytes(), vec![(2, ESC.to_vec())]);
}

#[gpui_kit::test]
fn the_keys_of_an_answer_keep_their_own_short_gap(cx: &mut TestAppContext) {
    // `press_in` is what an answer is typed with, down to the 70 ms of a person's keys: a Stop's gap is its card's, not this one.
    let opened = window_of(cx, &[("claude", Some("claude"))]);
    cx.update_window(opened.1, |_, _, cx| opened.2.update(cx, |ws, cx| ws.press_in(1, vec![Press::Down, Press::Enter], cx))).unwrap();
    assert_eq!(take_interrupted_bytes(), vec![(1, b"\x1b[B".to_vec())]);
    wait(cx, KEY_DELAY + Duration::from_millis(1));
    assert_eq!(take_later_bytes(), vec![(1, b"\r".to_vec())], "the second key of an answer comes after the 70 ms it always did");
}
