//! What the window's looks at its panes cost while nothing happens, counted in the work they do and never in time. A person's window may hold two hundred and fifty panes, and a look at all of them is made
//! every second: asking each pane which program is an agent's must not be a parse of every candidate's command line, and the screen of an agent that says nothing must not be made into text again
//! for every second that it is quiet. The panes are stand-ins on GPUI's test platform: nothing runs in them.

use crate::agents::BINARIES_BUILT;
use crate::terminal::SCREEN_READS;
use crate::testkit::steps::with;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn programs_built() -> usize {
    BINARIES_BUILT.with(std::cell::Cell::get)
}

fn screens_read() -> usize {
    SCREEN_READS.with(std::cell::Cell::get)
}

/// A window of `count` tabs with one pane each, numbered from 1, the program in front of each being `program`.
fn crowd(cx: &mut TestAppContext, count: PaneId, program: &'static str) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for id in 1..=count {
            tab_of(&mut ws, &[id], &format!("pane {id}"), window, cx);
            ws.panes[&id].terminal.update(cx, |terminal, _| terminal.process = Some(program.to_string()));
        }
        ws.active = 0;
        ws
    })
}

#[gpui_kit::test]
fn which_programs_are_agents_is_worked_out_once_for_two_hundred_and_fifty_panes_and_not_for_each(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = crowd(cx, 245, "zsh");
    with(cx, handle, &workspace, |ws, _, cx| {
        assert!(!ws.candidates.is_empty(), "the window knows agents that it could offer");
        let (before, candidates) = (programs_built(), ws.candidates.len());
        // The looks of three seconds, each asking it of every pane.
        for _ in 0..3 {
            ws.look_for_unknown_agents(cx);
            ws.look_at_silent_agents(cx);
        }
        let built = programs_built() - before;
        assert!(built <= candidates, "three looks at 245 panes parsed the command lines {built} times for {candidates} candidates");
    });
}

#[gpui_kit::test]
fn what_is_an_agent_follows_the_candidates_when_they_change(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = crowd(cx, 3, "zsh");
    with(cx, handle, &workspace, |ws, _, _| {
        assert!(ws.is_agent("claude"), "a candidate of the usual ones is known by its program");
        assert!(!ws.is_agent("zsh") && !ws.is_agent("my-agent"));
        ws.candidates = vec![Agent { name: "Mine".to_string(), command: "FAST=1 my-agent --fast".to_string(), listed: true, twin: None }];
        assert!(ws.is_agent("my-agent"), "a new candidate is known by its program, past the word that sets a variable");
        assert!(!ws.is_agent("claude"), "one that was taken away is not");
        ws.candidates.push(Agent { name: "Theirs".to_string(), command: "cursio acp -- their-agent".to_string(), listed: true, twin: Some("their-agent --terminal".to_string()) });
        assert!(ws.is_agent("their-agent"), "the form that runs in its own screen is the one that is in front in a pane");
        assert!(!ws.is_agent("cursio"), "and a Thread is carried by Cursio's own program, which is no agent's");
    });
}

#[gpui_kit::test]
fn the_screen_of_an_agent_that_says_nothing_is_read_again_only_after_it_has_printed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = crowd(cx, 60, "claude");
    with(cx, handle, &workspace, |ws, _, cx| {
        let before = screens_read();
        ws.look_at_silent_agents(cx);
        assert_eq!(screens_read() - before, 60, "the first look reads each of the sixty screens once");
        for _ in 0..5 {
            ws.look_at_silent_agents(cx);
        }
        assert_eq!(screens_read() - before, 60, "five more looks at screens that printed nothing read none");
        ws.panes[&7].terminal.update(cx, |terminal, _| terminal.print_now());
        ws.look_at_silent_agents(cx);
        assert_eq!(screens_read() - before, 61, "the screen that printed is read again, and only that one");
        ws.look_at_silent_agents(cx);
        assert_eq!(screens_read() - before, 61, "and it is quiet again");
    });
}

#[gpui_kit::test]
fn the_screen_of_a_program_that_may_be_an_agent_is_read_again_only_after_it_has_printed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = crowd(cx, 40, "zed-agent");
    with(cx, handle, &workspace, |ws, _, cx| {
        for pane in ws.panes.values() {
            pane.terminal.update(cx, |terminal, _| terminal.began_running_ago(SENSE_AFTER * 2));
        }
        let before = screens_read();
        ws.look_for_unknown_agents(cx);
        assert_eq!(screens_read() - before, 40, "the first look reads each of the forty screens once");
        for _ in 0..5 {
            ws.look_for_unknown_agents(cx);
        }
        assert_eq!(screens_read() - before, 40, "five more looks at screens that printed nothing read none");
        ws.panes[&7].terminal.update(cx, |terminal, _| terminal.print_now());
        ws.look_for_unknown_agents(cx);
        assert_eq!(screens_read() - before, 41, "the screen that printed is read again, and only that one");
    });
}

#[gpui_kit::test]
fn a_screen_that_was_read_long_ago_is_read_again_though_it_printed_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = crowd(cx, 4, "claude");
    with(cx, handle, &workspace, |ws, _, cx| {
        ws.look_at_silent_agents(cx);
        let before = screens_read();
        // A resize or a scroll through the history changes the text with no print: a screen read a long time ago is read once more.
        for pane in ws.panes.values_mut() {
            pane.seen_read = pane.seen_read.and_then(|at| at.checked_sub(SCREEN_REREAD));
        }
        ws.look_at_silent_agents(cx);
        assert_eq!(screens_read() - before, 4, "each of the four screens is read once more");
    });
}

#[gpui_kit::test]
fn a_pane_that_stopped_being_an_agents_is_not_read_and_is_read_when_it_is_one_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = crowd(cx, 2, "claude");
    with(cx, handle, &workspace, |ws, _, cx| {
        ws.look_at_silent_agents(cx);
        ws.panes[&1].terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string()));
        let before = screens_read();
        ws.look_at_silent_agents(cx);
        assert_eq!(screens_read() - before, 0, "a shell in front shows nothing to be read, and the other screen has printed nothing");
        assert!(ws.panes[&1].seen_read.is_none(), "what was read of the shell's pane is forgotten");
        ws.panes[&1].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        ws.look_at_silent_agents(cx);
        assert_eq!(screens_read() - before, 1, "the agent that is back in front is read at once");
    });
}
