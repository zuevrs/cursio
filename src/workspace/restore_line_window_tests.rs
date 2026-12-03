//! What a pane saves of an agent that a person started by hand (`restore_line.rs`): the words its card names, read once for each program, and never a key.
//! `terminal_agent::set_test_words` says what the program under the pane's shell was started with, because the process table is never read in a test.

use super::carry_on::{WhatToDo, decide};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::pr_loop::terminal_agent::set_test_words;
use super::*;
use crate::config::SavedAgent;
use crate::sessions::Product;
use gpui_kit::TestAppContext;

fn saved_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Option<SavedAgent> {
    cx.update(|cx| workspace.read(cx).saved_agent_for(id, cx))
}

#[gpui_kit::test]
fn an_agent_started_by_hand_is_saved_with_the_words_its_card_names_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[10], "typed", window, cx);
        ws.panes[&10].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        ws
    });
    set_test_words(10, Some(&["claude", "--model", "opus", "--dangerously-skip-permissions", "--api-key", "sk-SECRET-1", "explain-sk-SECRET-1"]));
    let saved = saved_of(cx, &workspace, 10).expect("the agent in the pane is saved");
    set_test_words(10, None);
    assert_eq!(saved.product, Some(Product::Claude));
    assert_eq!(saved.command.as_deref(), Some("claude --model opus --dangerously-skip-permissions"));
}

#[gpui_kit::test]
fn the_words_that_were_kept_go_back_into_the_line_that_resumes_the_session(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[10], "typed", window, cx);
        ws.panes[&10].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        ws
    });
    set_test_words(10, Some(&["/opt/homebrew/bin/claude", "--model=sonnet", "--effort", "high"]));
    let mut saved = saved_of(cx, &workspace, 10).expect("the agent in the pane is saved");
    set_test_words(10, None);
    saved.session = Some("sess-typed-1".to_string());
    match decide(&saved, |_| true, |_, _| true) {
        WhatToDo::Screen { command, .. } => assert_eq!(command, "claude --resume sess-typed-1 --model sonnet --effort high"),
        other => panic!("a session that is on disk is gone back to: {other:?}"),
    }
}

#[gpui_kit::test]
fn an_agent_typed_with_nothing_its_card_names_comes_back_as_the_card_says_it_did_before(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[10], "plain", window, cx);
        ws.panes[&10].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        ws
    });
    set_test_words(10, Some(&["claude", "--add-dir", "/work/other", "--settings", "{\"env\":{\"KEY\":\"sk-SECRET-2\"}}"]));
    let saved = saved_of(cx, &workspace, 10).expect("the agent in the pane is saved");
    set_test_words(10, None);
    assert_eq!(saved.command, None);
}

#[gpui_kit::test]
fn the_words_of_a_program_are_read_once_and_a_program_that_takes_its_place_is_read_again(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[10], "typed", window, cx);
        ws.panes[&10].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        ws
    });
    set_test_words(10, Some(&["claude", "--model", "opus"]));
    assert_eq!(saved_of(cx, &workspace, 10).and_then(|saved| saved.command).as_deref(), Some("claude --model opus"));
    // The table is not read again for the program that is still in front: what the first read said is what is saved.
    set_test_words(10, Some(&["claude", "--model", "sonnet"]));
    assert_eq!(saved_of(cx, &workspace, 10).and_then(|saved| saved.command).as_deref(), Some("claude --model opus"));
    // Another program in front is another reading.
    workspace.update(cx, |ws, cx| ws.panes[&10].terminal.update(cx, |terminal, _| terminal.process = Some("codex".to_string())));
    set_test_words(10, Some(&["codex", "--model", "gpt-5.5"]));
    let saved = saved_of(cx, &workspace, 10).expect("the agent in the pane is saved");
    set_test_words(10, None);
    assert_eq!((saved.product, saved.command.as_deref()), (Some(Product::Codex), Some("codex --model gpt-5.5")));
}

#[gpui_kit::test]
fn a_program_that_is_not_found_in_the_table_is_asked_for_again_a_few_times_and_then_let_go(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for id in [10, 11] {
            tab_of(&mut ws, &[id], "late", window, cx);
            ws.panes[&id].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        }
        ws
    });
    let late = ["claude", "--model", "opus"];
    // A program that has only just come in front may not be in the table at the first look.
    set_test_words(10, None);
    assert_eq!(saved_of(cx, &workspace, 10).and_then(|saved| saved.command), None);
    set_test_words(10, Some(&late));
    assert_eq!(saved_of(cx, &workspace, 10).and_then(|saved| saved.command).as_deref(), Some("claude --model opus"));
    // One that never is found is let go after a few looks, and the table is not walked at every save for it.
    set_test_words(11, None);
    for _ in 0..3 {
        assert_eq!(saved_of(cx, &workspace, 11).and_then(|saved| saved.command), None);
    }
    set_test_words(11, Some(&late));
    assert_eq!(saved_of(cx, &workspace, 11).and_then(|saved| saved.command), None);
    set_test_words(10, None);
    set_test_words(11, None);
}
