//! A program of a Thread that is one of the servers omp said it mounted is the agent's own and not what a command left (b2652): the tray is told by hand what the engine and
//! omp would tell it, through the window's own way in for a pane (`Terminal::hear_chat`, which hands the words of the servers to the notices and never to the log), so that
//! what is pinned is what a person sees. No agent and no program runs here.

use super::foot_height::drawn_with_card;
use super::*;
use crate::chat::How;
use crate::running::{Left, StopState};

fn left(pid: i32, since: u64, name: &str) -> Left {
    Left { pid, name: name.into(), folder: None, since, tail: Vec::new(), stop: StopState::Running }
}

/// What a command left: a dev server, and a runner of scripts that omp keeps for itself and that began while the same command was going.
fn what_was_left() -> Vec<Left> {
    vec![left(4101, 1_700_000_001, "npm run dev"), left(5101, 1_700_000_002, "node_repl")]
}

/// What omp says at its start of the server that it mounted, as a note of the Thread.
fn what_omp_says() -> Event {
    Event::Note { text: "xd://: mounted mcp__node_repl_js, mcp__node_repl_js_reset".into(), bad: false }
}

fn a_turn(then: Vec<Event>) -> Vec<Event> {
    let mut events = vec![
        Event::User { text: "start the server".into(), queued: false, files: Vec::new() },
        Event::Said { text: "It is running.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ];
    events.extend(then);
    events
}

/// What the list of what was left running says of the two programs once the window has been told all of it, in either order.
fn the_tray_after(events: Vec<Event>, cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn(events));
    handle
        .update(cx, |_, window, cx| {
            let _ = drawn_with_card(window, cx, &view, "chat-foot-chip-running", 700.0);
            for width in [300.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                assert!(boxes.contains_key("chat-tray-row-0") && !boxes.contains_key("chat-tray-row-1"), "at {width}: only the dev server is a program that the command left: {:?}", names_with(&boxes, "chat-tray"));
                assert!(boxes.contains_key("chat-tray-own-line"), "at {width}: and the runner is the one line of the agent's own: {:?}", names_with(&boxes, "chat-tray"));
            }
            click_named(window, cx, "chat-tray-own-line");
            let open = drawn_at(window, cx, 700.0);
            assert_eq!(names_with(&open, "chat-tray-own-row-").len(), 1, "it opens to the runner: {:?}", names_with(&open, "chat-tray-own"));
            assert!(open.keys().all(|name| !(name.starts_with("chat-tray-own") && name.contains("stop"))), "with no Stop");
            // The note of the servers is the window's notice and no row of the Thread, as it was (`chat::asides`): the log was never given the words.
            let log_knows = terminal.read(cx).chat().is_some_and(|log| log.mounts.servers().next().is_some());
            assert!(!log_knows, "the words of the fact are the notices', not the log's");
            // A list of the agent's own that the engine tells afterwards (nothing) does not take the runner back to the programs of the command.
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::OwnRunning { items: Vec::new() }], cx);
                cx.notify();
            });
            let after = drawn_at(window, cx, 700.0);
            assert!(!after.contains_key("chat-tray-row-1") && after.contains_key("chat-tray-own-line"), "{:?}", names_with(&after, "chat-tray"));
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_server_that_omp_mounted_and_that_a_command_left_is_in_the_agents_own_line_when_omp_says_it_first(cx: &mut TestAppContext) {
    the_tray_after(vec![what_omp_says(), Event::Running { items: what_was_left() }], cx);
}

#[gpui_kit::test]
fn a_server_that_omp_mounted_and_that_a_command_left_is_in_the_agents_own_line_when_the_programs_come_first(cx: &mut TestAppContext) {
    the_tray_after(vec![Event::Running { items: what_was_left() }, what_omp_says()], cx);
}

#[gpui_kit::test]
fn with_no_server_said_a_program_of_that_name_is_what_the_command_left_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn(vec![Event::Running { items: what_was_left() }]));
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-running", 700.0);
            assert!(boxes.contains_key("chat-tray-row-0") && boxes.contains_key("chat-tray-row-1"), "the other agents tell no names: both are programs of the command: {:?}", names_with(&boxes, "chat-tray"));
            assert!(!boxes.keys().any(|name| name.starts_with("chat-tray-own")), "and there is no line of the agent's own: {:?}", names_with(&boxes, "chat-tray-own"));
        })
        .unwrap();
}
