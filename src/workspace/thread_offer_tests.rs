//! The Thread of an agent that a person typed in a Terminal pane, offered in the same pane (`b1588`, `thread_offer.rs`).
//!
//! The windows are GPUI's test platform's, and the agent is a stand-in: its Thread line is a program that is there and runs nothing (`switch_unwritten_tests::stand_in`), the screen
//! is what the test says is in front (`process_is`, the alternate screen), and what a person typed is told as the server tells it (`Terminal::sent_for_test`). No real agent is
//! started, and nothing is typed into a shell.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, drawn, window};
use super::switch_unwritten_tests::{command_of, folder, screen_is_up, stand_in, with};
use super::*;
use crate::sessions::Product;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::Path;
use std::time::Duration;

/// The pane that a person typed the agent's name in, and the pane next to it that nobody typed in.
const PANE: PaneId = 61;
const NEXT: PaneId = 62;

/// What the offer is called for the pane: its line, its button and its cross, in the order that the registry lists them.
fn names(pane: PaneId) -> Vec<String> {
    let name = thread_offer::NAME;
    vec![format!("{name}-{pane}"), format!("{name}-close-{pane}"), format!("{name}-show-{pane}")]
}

fn offers(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    drawn(cx, handle, thread_offer::NAME)
}

/// A window with one tab of two Terminal panes, in front of a folder, with Claude Code's Thread line a stand-in.
fn two_panes(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: Product::Claude.name().to_string(), command: stand_in(Product::Claude) });
        tab_of(&mut ws, &[PANE, NEXT], "work", window, cx);
        ws.active = 0;
        ws
    })
}

/// The person typed `claude` and a Return `ago` ago, and the agent's own screen is up in the pane.
fn typed_the_agent(ws: &Workspace, pane: PaneId, ago: Duration, root: &Path, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.read(cx).sent_for_test(ago);
    screen_is_up(ws, pane, Product::Claude.key(), root, cx);
    cx.notify();
}

/// The program ends: the shell is in front again and the screen is the main one.
fn program_ends(ws: &Workspace, pane: PaneId, root: &Path, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.update(cx, |terminal, cx| {
        terminal.process_is("zsh", cx);
        terminal.cwd = Some(root.to_path_buf());
        let mut term = terminal.term.lock();
        Processor::<StdSyncHandler>::new().advance(&mut *term, b"\x1b[?1049l");
    });
    cx.notify();
}

#[gpui_kit::test]
fn an_agent_that_a_person_typed_in_a_terminal_is_offered_its_thread_in_the_same_pane_once_for_each_start(cx: &mut TestAppContext) {
    let dir = folder("thread-offer");
    let root = dir.join("project");
    let (_guard, handle, ws) = two_panes(cx);
    assert!(offers(cx, handle).is_empty(), "a shell has no agent to offer");

    // The person typed the name and a Return two seconds before the agent's screen came up: one line, with the button and the cross.
    with(cx, handle, &ws, |ws, _, cx| typed_the_agent(ws, PANE, Duration::from_secs(2), &root, cx));
    assert_eq!(offers(cx, handle), names(PANE), "the line, its button and its cross, over the pane that the name was typed in and over no other");

    // It is never taken for the person: the pane is still the agent's screen, in the same place.
    assert!(!cx.update(|cx| ws.read(cx).panes[&PANE].shows_chat()), "the offer does not switch the pane by itself");

    // The cross: gone for this start, and it stays gone while the program runs.
    click(cx, handle, thread_offer::NAME, &names(PANE)[1]);
    assert!(offers(cx, handle).is_empty(), "the cross puts the line away");
    assert!(offers(cx, handle).is_empty(), "and it does not come back for the same start");

    // The program ends and the person types the name again: that is another start, and it is offered again.
    with(cx, handle, &ws, |ws, _, cx| program_ends(ws, PANE, &root, cx));
    assert!(offers(cx, handle).is_empty(), "the line is gone with the program");
    with(cx, handle, &ws, |ws, _, cx| typed_the_agent(ws, PANE, Duration::from_secs(1), &root, cx));
    assert_eq!(offers(cx, handle), names(PANE), "the next start has its line");

    // The button is the head's door: the Thread of the agent opens in this pane.
    click(cx, handle, thread_offer::NAME, &names(PANE)[2]);
    let (gone, opened) = cx.update(|cx| {
        let ws = ws.read(cx);
        let new = ws.panes.keys().copied().find(|id| *id != PANE && *id != NEXT);
        (!ws.panes.contains_key(&PANE), new.map(|id| command_of(ws, id, cx)).unwrap_or_default())
    });
    assert!(gone, "the pane that the Thread opens in takes the place of the screen");
    assert!(opened.contains(" acp ") && opened.contains("Claude Code"), "the Thread of Claude Code is what opens: {opened}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn nothing_is_offered_for_an_agent_that_nobody_typed_or_a_pane_that_is_not_a_screen(cx: &mut TestAppContext) {
    let dir = folder("thread-offer-nobody");
    let root = dir.join("project");
    let (_guard, handle, ws) = two_panes(cx);

    // The agent came up in the pane and no Return was typed in it: a tab that was started with the agent's line, or an agent that another agent started.
    with(cx, handle, &ws, |ws, _, cx| screen_is_up(ws, PANE, Product::Claude.key(), &root, cx));
    assert!(offers(cx, handle).is_empty(), "nobody typed the name here, so there is nothing to teach");

    // A Return that was typed long before the program came is not the line that started it.
    with(cx, handle, &ws, |ws, _, cx| {
        program_ends(ws, PANE, &root, cx);
        typed_the_agent(ws, NEXT, Duration::from_secs(600), &root, cx);
    });
    assert!(offers(cx, handle).is_empty(), "ten minutes before is not the start");

    // A program that is no agent, typed, has no Thread to offer; and an agent that is in front but has drawn nothing yet is no screen: the line waits for it.
    with(cx, handle, &ws, |ws, _, cx| {
        program_ends(ws, NEXT, &root, cx);
        ws.panes[&NEXT].terminal.read(cx).sent_for_test(Duration::from_secs(1));
        ws.panes[&NEXT].terminal.update(cx, |terminal, cx| terminal.process_is("htop", cx));
    });
    assert!(offers(cx, handle).is_empty(), "htop has no Thread");
    with(cx, handle, &ws, |ws, _, cx| {
        program_ends(ws, NEXT, &root, cx);
        ws.panes[&NEXT].terminal.read(cx).sent_for_test(Duration::from_secs(1));
        ws.panes[&NEXT].terminal.update(cx, |terminal, cx| terminal.process_is(Product::Claude.key(), cx));
    });
    assert!(offers(cx, handle).is_empty(), "the agent is in front and its own screen is not up");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_line_sent_into_the_agent_leaves_the_offer_where_it_stood(cx: &mut TestAppContext) {
    let dir = folder("thread-offer-more");
    let root = dir.join("project");
    let (_guard, handle, ws) = two_panes(cx);
    with(cx, handle, &ws, |ws, _, cx| typed_the_agent(ws, PANE, Duration::from_secs(2), &root, cx));
    assert_eq!(offers(cx, handle), names(PANE));
    // The person's first message inside the agent is a Return too: the line is about how the agent was started, and stays until the cross or the end.
    with(cx, handle, &ws, |ws, _, cx| {
        ws.panes[&PANE].terminal.read(cx).sent_for_test(Duration::ZERO);
        cx.notify();
    });
    assert_eq!(offers(cx, handle), names(PANE), "a line sent into the agent leaves the offer where it stood");
    let _ = std::fs::remove_dir_all(&dir);
}
