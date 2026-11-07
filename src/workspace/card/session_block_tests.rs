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

// ---- s3
use gpui_kit::test::TestWindowExt as _;

/// `count` sessions of Claude Code, the newest first as a read gives them, each with an id of its own (the marks of a test run are one file
/// for the whole process).
fn many(tag: &str, count: usize) -> Vec<sessions::Past> {
    (0..count).map(|n| past(&format!("{tag}-{n}"), &format!("Session {tag} {n}"), 60 + n as u64)).collect()
}

/// How many sessions the panel lists under the days: the rows that are drawn, which `More sessions` has let through.
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    let root = PathBuf::from(ROOT);
    cx.update(|cx| view.update(cx, |ws, cx| ws.shown_earlier_rows(&root, cx).len()))
}

#[gpui_kit::test]
fn a_panel_that_was_open_before_shows_its_last_list_in_the_first_frame(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 380.0, many("last", 4));
    settle(cx, handle);
    assert!(drawn(cx, handle, "state-sessions-loading").is_empty(), "the panel of the test has its list");
    // Shut, and open again as a press on the Sessions button does: the list that was read is in the first frame and not a block that says
    // that it is reading (it is read again behind it, and what that finds takes its place).
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.files.sessions.open = false;
            ws.card_open(View::Sessions, window, cx);
        })
    })
    .expect("the window is open");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(drawn(cx, handle, "state-sessions-loading").is_empty(), "no block of one word at the open");
    assert_eq!(listed(cx, &view), 4, "the list of the last read is what the panel draws");
}
