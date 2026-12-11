//! A Thread that was opened a moment ago, and whose program has not said a word yet, is saved by the line it was started with, as one that has spoken is. A window that is cut off
//! in that moment (the app and its server killed, a power cut) leaves a layout that names the Thread, and the next start begins it again as a Thread of the same agent, or goes
//! back to the session it was opened on. Before `thread_at_once` the pane was a bare shell until the program wrote its first line, and a layout written then said so.
//!
//! The windows are those of `thread_at_once_tests`; nothing is spawned, and what the program would say is not said.

use super::carry_on::{self, WhatToDo};
use super::thread_at_once_tests::{empty_window, folder, new_tab, with};
use super::*;
use crate::sessions::Product;
use gpui_kit::TestAppContext;

const PRODUCT: Product = Product::Omp;

/// The line that starts the Thread of `PRODUCT` with a stand-in program, never the agent's own adapter, and goes back to `session` where one is said.
fn line(session: Option<&str>) -> String {
    let resume = session.map(|id| format!(" --resume {id}")).unwrap_or_default();
    format!("\"$CURSIO_BIN\" acp --name \"{}\"{resume} -- /bin/sh\r", PRODUCT.name())
}

#[gpui_kit::test]
fn a_thread_opened_a_moment_ago_is_in_the_layout_as_a_thread_and_a_restart_begins_it_again_by_its_line(cx: &mut TestAppContext) {
    let root = folder("saved-at-once-new");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &line(None));
    // The layout that the window writes in its first moment, before the program has told anything.
    let (saved, layout) = with(cx, scene.1, &scene.2, move |ws, _, cx| (ws.saved_agent_for(pane, cx), ws.state(cx)));
    let _ = std::fs::remove_dir_all(&root);
    let saved = saved.expect("a Thread that was opened a moment ago is saved, though its program has not said a word");
    assert!(saved.chat && !saved.spoken && saved.session.is_none(), "a Thread nobody spoke in, with no session yet: {saved:?}");
    assert!(saved.command.as_deref().is_some_and(|command| command.contains("acp --name")), "it keeps the line it was started with: {saved:?}");
    let in_layout = layout.tabs[0].agents.get(&pane).expect("the layout that the window writes holds the Thread of the pane");
    assert_eq!((in_layout.chat, in_layout.spoken), (true, false), "{in_layout:?}");
    // The next start begins it again as a Thread of the same agent with the same program: no session was filed, and none is gone.
    let action = carry_on::decide_with_rows(&saved, |_| true, |_, _| false, |_| false);
    let WhatToDo::Blank { command, label } = action else { panic!("{action:?}") };
    assert_eq!(label, PRODUCT.name());
    assert_eq!(command, format!("\"$CURSIO_BIN\" acp --name \"{}\" -- /bin/sh", PRODUCT.name()), "the Thread comes back as a Thread, not as a shell with the line in it");
}

#[gpui_kit::test]
fn a_thread_opened_to_go_back_to_a_session_keeps_it_in_the_layout_before_its_program_says_a_word(cx: &mut TestAppContext) {
    let root = folder("saved-at-once-resume");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &line(Some("omp-session-1")));
    // What the window tells the pane it resumes, as every way of going back to a session does (`pane_resumes`).
    with(cx, scene.1, &scene.2, move |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.resumes("omp-session-1".to_string())));
    let saved = with(cx, scene.1, &scene.2, move |ws, _, cx| ws.saved_agent_for(pane, cx));
    let _ = std::fs::remove_dir_all(&root);
    let saved = saved.expect("the Thread is saved at once");
    assert_eq!(saved.session.as_deref(), Some("omp-session-1"), "the session that it was opened on is what a restart goes back to: {saved:?}");
    let action = carry_on::decide_with_rows(&saved, |_| true, |_, _| true, |_| false);
    let WhatToDo::Chat { command, session, .. } = action else { panic!("{action:?}") };
    assert_eq!(session, "omp-session-1");
    assert!(command.contains("--resume omp-session-1"), "{command}");
}

#[gpui_kit::test]
fn a_line_that_is_no_thread_leaves_no_record_in_the_layout(cx: &mut TestAppContext) {
    let root = folder("saved-at-once-shell");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, "ls -la\r");
    let layout = with(cx, scene.1, &scene.2, move |ws, _, cx| ws.state(cx));
    let _ = std::fs::remove_dir_all(&root);
    assert!(layout.tabs[0].agents.get(&pane).is_none(), "a program in a shell is no Thread: {:?}", layout.tabs[0].agents);
}
