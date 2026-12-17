//! A window that attaches to a Thread that the server kept running goes on with the line that began it.
//!
//! The server holds the program of a pane and not the line that it was begun with. A window that was closed and opened again over the same server saved the Thread's record with no line, and
//! when the machine was restarted later the record had no adapter to run: a custom agent's Thread came back as `not installed`, with none of its rows. The record that the layout before
//! saved still has the line (`SavedAgent::command`), and the window that attaches puts it back on the pane (`carry_on::keep_line_of`). Windows are stand-ins and nothing is spawned.

use super::carry_on::{self, WhatToDo};
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::chat::Event;
use crate::config::SavedAgent;
use crate::testkit::wire::pane_info_for_test;
use crate::vendors::restart_words::Rule;
use gpui_kit::TestAppContext;

/// The line of a custom agent's Thread, as the layout names it (no carriage return).
const LINE: &str = "\"$CURSIO_BIN\" acp --name \"Alpha\" --tools panes -- /opt/alpha/bin/alpha-agent";
const SERVER: u64 = 4_000_000_071;
const PANE: u32 = 7;
const SESSION: &str = "alpha-session-1";

/// The layout that the window before saved: one tab with the Thread of the custom agent, which had been spoken in, on server `SERVER`.
fn layout_with_a_thread() -> State {
    let text = serde_json::json!({
        "server_id": SERVER,
        "active": 0,
        "tabs": [{
            "root": { "leaf": { "pane": PANE, "cwd": null } },
            "focused": PANE,
            "agents": { PANE.to_string(): { "agent": "Alpha", "command": LINE, "session": SESSION, "chat": true, "seen_at": 5 } }
        }]
    })
    .to_string();
    serde_json::from_str(&text).expect("a layout this build reads")
}

/// A window that attaches to the pane `PANE` that the server runs as `process`, over `layout_with_a_thread`.
fn attached(cx: &mut TestAppContext, process: &str) -> (crate::probe::WindowGuard, Entity<Workspace>) {
    let running = vec![PaneInfo { pid: 101, process: process.to_string(), cwd: Some("/tmp/project".to_string()), ..pane_info_for_test(PANE) }];
    let kept = Session::from_panes_for_test(SERVER, running);
    let state = layout_with_a_thread();
    // The made-up shell of the pane has no programs under it: the window is not to look in this machine's process table for them.
    super::panes::set_pane_procs_for_test(PANE, 101, Vec::new());
    let (guard, _handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.session = kept;
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws.session.unregister(PANE);
        ws
    });
    (guard, workspace)
}

/// The Thread of the pane says hello, as its engine does a moment after the window attaches.
fn says_hello(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&PANE].terminal.clone();
        let told = [Event::Reset, Event::Hello { who: "Alpha".into(), cwd: "/tmp/project".into(), ready: true, session: Some(SESSION.into()) }];
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    });
    cx.run_until_parked();
}

fn saved_now(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> SavedAgent {
    cx.update(|cx| workspace.read(cx).saved_agent_for(PANE, cx)).expect("the layout saves the Thread of the pane")
}

#[gpui_kit::test]
fn a_thread_that_the_window_attaches_to_is_saved_again_with_the_line_that_began_it(cx: &mut TestAppContext) {
    let (_guard, workspace) = attached(cx, "cursio");
    says_hello(cx, &workspace);
    let saved = saved_now(cx, &workspace);
    assert_eq!(saved.session.as_deref(), Some(SESSION), "the same Thread: {saved:?}");
    assert_eq!(saved.command.as_deref(), Some(LINE), "the line that began it is not lost: {saved:?}");
}

#[gpui_kit::test]
fn the_next_start_brings_the_custom_agents_thread_back_from_the_layout_that_was_saved_after_an_attach(cx: &mut TestAppContext) {
    let (_guard, workspace) = attached(cx, "cursio");
    says_hello(cx, &workspace);
    let saved = saved_now(cx, &workspace);
    // The machine is started again: a new server has none of the panes, and this record is all that says what ran in them.
    match carry_on::decide_under(&saved, Rule::default(), |_| true, |_, _| true) {
        WhatToDo::Chat { command, session, .. } => {
            assert_eq!(session, SESSION);
            assert!(command.contains(&format!("--resume {SESSION}")), "the Thread goes back to its session: {command}");
            assert!(command.ends_with("-- /opt/alpha/bin/alpha-agent"), "with the adapter of the agent: {command}");
        }
        other => panic!("the Thread is brought back, and was told as {other:?}"),
    }
}

#[gpui_kit::test]
fn a_pane_whose_program_went_while_the_window_was_away_is_not_given_the_line_of_the_program_that_ran(cx: &mut TestAppContext) {
    // A shell is in front of the pane now: whatever is typed there next is no part of the Thread's line.
    let (_guard, workspace) = attached(cx, "zsh");
    let line = cx.update(|cx| workspace.read(cx).panes[&PANE].terminal.read(cx).record_line().map(str::to_string));
    assert_eq!(line, None, "the shell of the pane has no agent's line");
}
