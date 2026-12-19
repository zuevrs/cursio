//! The link of a Thread in a window (b3588, b3634): `Copy link to this Thread` puts `cursio://thread?agent=KEY&session=ID` of the pane that has the keyboard on the clipboard, and
//! the window opens such a link by going to the pane that has the session open, or by taking the session back from the agent's own files as a row of the sessions does.
//! GPUI's test platform: the panes are stand-ins whose sessions are closed, and an agent in a pane is told as the pane's own record says it (`Terminal::process` and the
//! session the pane was started to go back to, `Terminal::resumes`). No agent is started and no file of an agent is read.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::float_window_tests::{Scene, open, run};
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::deeplink::Link;
use crate::palette::{Choice, Command};
use gpui_kit::TestAppContext;

const SESSION: &str = "0b6d3f0e-1111-4222-8333-444455556666";

/// The pane `id` has `program` in it, in the session `session` when there is one.
fn agent_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, program: &str, session: Option<&str>) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&id].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            terminal.process = Some(program.to_string());
            if let Some(session) = session {
                terminal.resumes(session.to_string());
            }
        })
    });
}

/// The commands that the palette lists now.
fn listed(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<Command> {
    cx.update(|cx| {
        workspace
            .read(cx)
            .palette_entries(cx)
            .into_iter()
            .filter_map(|entry| match entry.choice {
                Choice::Command(command) => Some(command),
                _ => None,
            })
            .collect()
    })
}

fn scene(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, workspace) = open(cx, &[&[1, 2]]);
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(1, window, cx));
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn the_palette_offers_the_link_over_a_thread_that_has_told_its_session_and_the_row_puts_the_link_on_the_clipboard(cx: &mut TestAppContext) {
    let home = TestHome::new("link-row");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(1, "claude")], false);
    assert!(!listed(cx, &workspace).contains(&Command::CopyThreadLink), "a pane that has begun no Thread has no session to link to");
    begins_a_thread(&workspace, 1, "Claude Code", &home, cx);
    run(cx, handle, &workspace, |_, _, _| {});
    assert!(cx.update(|cx| workspace.read(cx).panes[&1].shows_chat()), "the pane shows a Thread");
    assert!(listed(cx, &workspace).contains(&Command::CopyThreadLink), "a Thread that has told its session has a link");
    run(cx, handle, &workspace, |ws, window, cx| ws.run_command(Command::CopyThreadLink, window, cx));
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("cursio://thread?agent=claude&session=agent-door-1"), "the agent's key and the session of the Thread");
}

#[gpui_kit::test]
fn the_palette_offers_no_link_over_a_shell_or_an_agents_own_screen_which_keeps_the_key_for_the_last_output(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    assert!(!listed(cx, &workspace).contains(&Command::CopyThreadLink), "a plain shell has no session to link to");
    agent_in(cx, &workspace, 1, "claude", None);
    run(cx, handle, &workspace, |_, _, _| {});
    assert_eq!(cx.update(|cx| workspace.read(cx).thread_link_of(1, cx)), None, "an agent that has said no session has no link");
    agent_in(cx, &workspace, 1, "claude", Some(SESSION));
    run(cx, handle, &workspace, |_, _, _| {});
    let link = cx.update(|cx| workspace.read(cx).thread_link_of(1, cx));
    assert_eq!(link.as_deref(), Some(format!("cursio://thread?agent=claude&session={SESSION}").as_str()), "the pane has a link in either form");
    assert!(!listed(cx, &workspace).contains(&Command::CopyThreadLink), "the key of the row is the Terminal's own for the last output there, so the row is over a Thread only");
}

#[gpui_kit::test]
fn a_link_takes_the_window_to_the_pane_that_holds_the_session_and_opens_no_second_pane_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1], &[2]]);
    agent_in(cx, &workspace, 2, "claude", Some(SESSION));
    let link = Link::Thread { agent: "claude".to_string(), session: SESSION.to_string(), message: None };
    run(cx, handle, &workspace, |ws, window, cx| ws.open_link(Ok(link), window, cx));
    let (active, focused, tabs) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.active, ws.tabs[ws.active].focused, ws.tabs.len())
    });
    assert_eq!((active, focused), (1, 2), "the tab that holds the session comes to the front, with the pane that holds it");
    assert_eq!(tabs, 2, "two panes in one session make each other wait, so none is opened");
}

#[gpui_kit::test]
fn a_link_names_its_agent_and_a_pane_of_another_agent_in_a_session_of_the_same_number_is_not_taken_to(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1], &[2]]);
    agent_in(cx, &workspace, 2, "claude", Some(SESSION));
    // The link is Codex's: the session of Claude that has the same number is another Thread, and nothing of Codex's is in the window.
    let link = Link::Thread { agent: "codex".to_string(), session: SESSION.to_string(), message: None };
    run(cx, handle, &workspace, |ws, window, cx| ws.open_link(Ok(link), window, cx));
    let (active, focused, tabs, said) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.active, ws.tabs[ws.active].focused, ws.tabs.len(), ws.panes[&1].note.as_ref().map(|note| note.bad))
    });
    assert_eq!((active, focused), (0, 1), "the window stays where it was: the pane of the other agent is not the Thread that the link names");
    assert_eq!(tabs, 2, "and no tab is opened for a session that this Mac does not have");
    assert_eq!(said, Some(true), "the pane in front says so, as a trouble");
}

#[gpui_kit::test]
fn a_link_to_a_session_that_this_mac_does_not_have_opens_nothing_and_says_so_in_the_pane_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let before = cx.update(|cx| workspace.read(cx).tabs.len());
    let link = Link::Thread { agent: "claude".to_string(), session: SESSION.to_string(), message: Some(2) };
    run(cx, handle, &workspace, |ws, window, cx| ws.open_link(Ok(link), window, cx));
    let (after, said) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.tabs.len(), ws.panes[&1].note.as_ref().map(|note| note.bad))
    });
    assert_eq!(after, before, "no session was found, so no tab was opened");
    assert_eq!(said, Some(true), "the pane that has the keyboard says that nothing was opened, as a trouble");
}
