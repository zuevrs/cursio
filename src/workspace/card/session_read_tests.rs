//! Mark as read and Mark as unread in the menu of the row of an agent in the Sessions panel (b3705). A window of GPUI's test platform with stand-in panes, clicked through
//! the real input path.

use super::session_archive_tests::ROOT;
use super::session_dots_tests::{at, head_menu, put_the_menu_away};
use super::session_flat_tests::panel_at_work;
use super::*;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// What the agent of a pane says of how it stands.
pub(super) fn say(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, state: crate::wire::AgentState) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| {
            if let Some(status) = terminal.status.as_mut() {
                status.state = state;
            }
        });
        view.update(cx, |_, cx| cx.notify());
    });
}

/// Two agents, each in a tab of its own (the first tab is the one in front, at work), the second a Thread that finished: its word is `Done`. A Thread is an agent when it
/// has said nothing, as a program that runs in a terminal is; a stand-in pane that has only a word is none without it.
fn two_agents(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let opened = panel_at_work(cx, &[("Review the plan", "Claude"), ("Fix the build", "Claude")], Vec::new());
    cx.update(|cx| {
        let terminal = opened.2.read(cx).panes[&2].terminal.clone();
        let hello = crate::chat::Event::Hello { who: "Claude Code".into(), cwd: ROOT.into(), ready: true, session: Some("read-2".into()) };
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
    });
    cx.run_until_parked();
    say(cx, &opened.2, 2, crate::wire::AgentState::Done);
    opened
}

/// Whether the window rings for the pane: the flag that the tab's dot, the jump key and the count of the dock read.
fn attention(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| view.read(cx).panes[&pane].attention)
}

fn set_attention(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, on: bool) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.panes.get_mut(&pane).expect("the pane").attention = on;
            cx.notify();
        })
    });
}

fn family_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_family_menu(pane, at(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle, "family-menu-")
}

#[gpui_kit::test]
fn the_menu_of_a_finished_agent_that_was_not_looked_at_says_mark_as_read_and_one_that_was_looked_at_says_mark_as_unread(cx: &mut TestAppContext) {
    let (_guard, handle, view) = two_agents(cx);
    set_attention(cx, &view, 2, true);
    let lines = head_menu(cx, handle, &view, 2);
    assert!(lines.iter().any(|name| name == "pane-menu-mark-read"), "the window rings for it, so the row can be marked as read: {lines:?}");
    assert!(!lines.iter().any(|name| name == "pane-menu-mark-unread"), "{lines:?}");
    click(cx, handle, "pane-menu-", "pane-menu-mark-read");
    assert!(!attention(cx, &view, 2), "Mark as read: the window does not ring for it any more");
    let lines = head_menu(cx, handle, &view, 2);
    assert!(lines.iter().any(|name| name == "pane-menu-mark-unread") && !lines.iter().any(|name| name == "pane-menu-mark-read"), "now it can be marked as unread: {lines:?}");
    click(cx, handle, "pane-menu-", "pane-menu-mark-unread");
    assert!(attention(cx, &view, 2), "Mark as unread: the window rings for it again");
}

#[gpui_kit::test]
fn an_agent_at_work_has_no_line_to_mark_it_as_unread_and_the_agent_in_front_has_it_once_its_work_was_read(cx: &mut TestAppContext) {
    let (_guard, handle, view) = two_agents(cx);
    // MENDED to the new fact (his b4146): the agent in front has the line to mark it as unread once what it did was read. It had none while the next frame looked at the pane and put the
    // ring out; a pane that is marked while it is in front is left alone until it has been left now (`unread_marks.rs`). While what it did rings, its line is still Mark as read.
    say(cx, &view, 1, crate::wire::AgentState::Done);
    let lines = head_menu(cx, handle, &view, 1);
    assert!(!lines.iter().any(|name| name == "pane-menu-mark-unread") && lines.iter().any(|name| name == "pane-menu-mark-read"), "the agent in front that is done: {lines:?}");
    click(cx, handle, "pane-menu-", "pane-menu-mark-read");
    let lines = head_menu(cx, handle, &view, 1);
    assert!(lines.iter().any(|name| name == "pane-menu-mark-unread"), "the agent in front, once it was read: {lines:?}");
    put_the_menu_away(cx, handle, &view);
    // The second one is at work again: nothing has been said that could be read or not.
    say(cx, &view, 2, crate::wire::AgentState::Working);
    let lines = head_menu(cx, handle, &view, 2);
    assert!(!lines.iter().any(|name| name.starts_with("pane-menu-mark-")), "an agent at work: {lines:?}");
}

#[gpui_kit::test]
fn the_menu_of_a_row_of_a_family_has_the_same_two_lines(cx: &mut TestAppContext) {
    let (_guard, handle, view) = two_agents(cx);
    cx.update(|cx| view.read(cx).session.set_parent_for_test(2, Some(1)));
    set_attention(cx, &view, 2, true);
    let lines = family_menu(cx, handle, &view, 2);
    assert!(lines.iter().any(|name| name == "family-menu-mark-read"), "{lines:?}");
    click(cx, handle, "family-menu-", "family-menu-mark-read");
    assert!(!attention(cx, &view, 2));
    let lines = family_menu(cx, handle, &view, 2);
    assert!(lines.iter().any(|name| name == "family-menu-mark-unread"), "{lines:?}");
    click(cx, handle, "family-menu-", "family-menu-mark-unread");
    assert!(attention(cx, &view, 2));
}
