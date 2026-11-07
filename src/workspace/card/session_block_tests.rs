//! The Sessions panel after build164 (the owner's A608: "I do not understand why these buttons are in the Sessions block"): what the window
//! draws for the agents that it asks, and what it keeps and says of what they answered. The rules are with their code (`asked`,
//! `session_rows`, `session_tail`); these say what the window does.

use super::session_archive_tests::{ROOT, panel, past, settle};
use super::*;
use crate::workspace::popover_kit::{drawn, spots};
use gpui_kit::{Entity, TestAppContext};

/// An agent of a person's own that a package runner fetches: its line, `Load`, is asked only when it is pressed.
fn fetched() -> crate::agents::Agent {
    crate::agents::Agent { name: "Fetched".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Fetched\" -- npx fetched-agent".to_string(), listed: true, twin: None }
}

/// The stops that a key walks to at the foot of the list.
fn stops(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<Tail> {
    let root = PathBuf::from(ROOT);
    cx.update(|cx| view.update(cx, |ws, cx| ws.sessions_tail(&root, cx)))
}

#[gpui_kit::test]
fn the_panel_draws_no_load_row_for_the_agents_whose_sessions_are_files_and_keeps_the_row_of_a_persons_own_agent(cx: &mut TestAppContext) {
    let list = vec![past("block-1", "Fix the loader", 60), past("block-2", "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 380.0, list);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            // A computer with Node, and with the agents whose sessions are files (the adapters that Claude Code, Codex and pi run through
            // are fetched by `npx`), and a person's own agent that `npx` fetches.
            let mut candidates = crate::agents::candidates(&crate::config::Config::default());
            candidates.push(fetched());
            ws.candidates = candidates;
            ws.found = ["npx", "claude", "codex", "omp", "pi"].iter().map(|program| program.to_string()).collect();
            cx.notify();
        })
    });
    settle(cx, handle);
    let boxes = spots(cx, handle, "session-");
    let asks: Vec<&String> = boxes.keys().filter(|name| name.starts_with("session-ask")).collect();
    assert_eq!(asks, ["session-ask-0"], "ONE `Load` row, and it is the line of the person's own agent: {boxes:?}");
    assert_eq!(stops(cx, &view), [Tail::Ask("Fetched".to_string())], "and that is the one stop of a key under the last session");
    let others: Vec<String> = view.read_with(cx, |ws, _| ws.card_askers().into_iter().map(|asker| asker.name).collect());
    assert_eq!(others, ["Fetched"], "no other agent is asked on this computer, by itself or by a click");
    assert_eq!(drawn(cx, handle, "session-ask-").len(), 1);
}
