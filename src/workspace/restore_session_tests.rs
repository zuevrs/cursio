//! The session that an agent started by hand names in its own words (`restore_line.rs`, `vendors::restart_session`): read once for each program from the process table, kept only
//! where the line is plain about it, and never in the place of one that the agent said itself. `terminal_agent::set_test_words` says what the program under the pane's shell was
//! started with, because the process table is never read in a test.

use super::carry_on::{WhatToDo, decide};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::pr_loop::terminal_agent::set_test_words;
use super::*;
use crate::config::SavedAgent;
use crate::sessions::Product;
use gpui_kit::TestAppContext;

const ID: &str = "ses_5a8e9d3b6ffeL0qB1ZXkzMDGpA";

fn saved_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Option<SavedAgent> {
    cx.update(|cx| workspace.read(cx).saved_agent_for(id, cx))
}

/// A window with one pane for each of `ids`, each in a tab of its own, with `program` in front of it. The window's lock is the caller's to hold until the test ends.
fn panes_of(cx: &mut TestAppContext, program: &'static str, ids: &'static [PaneId]) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for id in ids {
            tab_of(&mut ws, &[*id], "typed", window, cx);
            ws.panes[id].terminal.update(cx, |terminal, _| terminal.process = Some(program.to_string()));
        }
        ws
    })
}

#[gpui_kit::test]
fn an_agent_typed_with_its_session_in_the_line_is_saved_with_that_session_and_no_other_word(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = panes_of(cx, "opencode", &[10]);
    set_test_words(10, Some(&["opencode", "--api-key", "sk-SECRET-1", "--session", ID, "explain-sk-SECRET-2"]));
    let saved = saved_of(cx, &workspace, 10).expect("the agent in the pane is saved");
    set_test_words(10, None);
    assert_eq!(saved.product, Some(Product::OpenCode));
    assert_eq!(saved.session.as_deref(), Some(ID));
    // The session is the only thing of the line that came out of it: the key and the prompt are in no field of the record.
    assert_eq!(saved.command, None);
    assert!(!format!("{saved:?}").contains("SECRET"));
}

#[gpui_kit::test]
fn the_session_that_was_read_is_gone_back_to_where_it_is_on_disk_and_not_where_it_is_not(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = panes_of(cx, "opencode", &[10]);
    set_test_words(10, Some(&["opencode", "--session", ID]));
    let saved = saved_of(cx, &workspace, 10).expect("the agent in the pane is saved");
    set_test_words(10, None);
    match decide(&saved, |_| true, |_, _| true) {
        WhatToDo::Screen { command, .. } => assert!(command.contains(ID), "{command}"),
        other => panic!("a session that is on disk is gone back to: {other:?}"),
    }
    assert!(!matches!(decide(&saved, |_| true, |_, _| false), WhatToDo::Screen { .. }), "a session that is not on disk is not started");
}

#[gpui_kit::test]
fn a_session_that_the_agent_said_is_never_taken_from_the_line(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = panes_of(cx, "opencode", &[10]);
    workspace.update(cx, |ws, cx| ws.panes[&10].terminal.update(cx, |terminal, _| terminal.agent_says_session("ses_told_by_the_agent_1")));
    set_test_words(10, Some(&["opencode", "--session", ID]));
    let saved = saved_of(cx, &workspace, 10).expect("the agent in the pane is saved");
    set_test_words(10, None);
    assert_eq!(saved.session.as_deref(), Some("ses_told_by_the_agent_1"));
}

#[gpui_kit::test]
fn a_line_that_leaves_a_doubt_or_names_no_id_saves_no_session(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = panes_of(cx, "opencode", &[10, 11, 12, 13]);
    let second = "ses_6b9f0e4c7aafM1rC2AYlaNEHqB";
    let lines: [(PaneId, Vec<&str>); 4] = [
        (10, vec!["opencode", "--session", "latest"]),
        (11, vec!["opencode", "--session", ID, "--session", second]),
        (12, vec!["opencode", "--model", "x/y"]),
        (13, vec!["opencode", "--session"]),
    ];
    for (id, words) in &lines {
        set_test_words(*id, Some(words));
        let saved = saved_of(cx, &workspace, *id).expect("the agent in the pane is saved");
        set_test_words(*id, None);
        assert_eq!(saved.session, None, "{words:?}");
    }
}

#[gpui_kit::test]
fn the_words_of_a_program_are_read_once_for_its_session_as_they_are_for_its_line(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = panes_of(cx, "opencode", &[10]);
    set_test_words(10, Some(&["opencode"]));
    assert_eq!(saved_of(cx, &workspace, 10).and_then(|saved| saved.session), None);
    // What a program was started with does not change, and the table is not walked at every save: the first look is what is saved.
    set_test_words(10, Some(&["opencode", "--session", ID]));
    assert_eq!(saved_of(cx, &workspace, 10).and_then(|saved| saved.session), None);
    set_test_words(10, None);
}
