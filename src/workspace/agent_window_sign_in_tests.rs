//! An agent that is taken into a window of its own, or given back, while it signs in at the terminal of its pane (`agent_window.rs`): the window that takes it shows the screen that the
//! sign-in is gone through on, as the window that gave it up did, and not the Thread over it (`Workspace::chat_changed`). The person is at a choice there (the agent's own sign-in asks
//! which way), and a window that is opened for the agent must not move him off it. The windows are stand-ins over a session of the test and nothing is spawned; the Thread is told what
//! its program says when it lends the terminal to the sign-in (`Event::Login`).

use super::agent_window_move_tests::{move_it, press_the_red_button, seat_of, three_tabs};
use super::*;
use crate::chat::Event;
use gpui_kit::TestAppContext;

/// The program of pane `id` of `workspace` says that its agent's sign-in goes on at the terminal of the pane (`on`), or that it is over.
fn signs_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, on: bool) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Login { on }], cx));
    });
    cx.run_until_parked();
}

/// What pane `id` of `workspace` shows, the conversation (`true`) or the screen of the pane (`false`), and whether its agent is signing in.
fn shown_and_signing_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> (bool, bool) {
    cx.update(|cx| {
        let pane = &workspace.read(cx).panes[&id];
        (pane.chat_shown, pane.terminal.read(cx).signing_in())
    })
}

#[gpui_kit::test]
fn an_agent_that_signs_in_at_its_terminal_keeps_that_screen_in_the_window_it_is_taken_into(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert_eq!(shown_and_signing_in(cx, &first, 2), (true, false), "a Thread that is not signing in shows the conversation");
    signs_in(cx, &first, 2, true);
    assert_eq!(shown_and_signing_in(cx, &first, 2), (false, true), "the window that has the agent shows the screen for its sign-in");
    assert!(move_it(cx, handle, &first, 2));
    let (_, agent) = seat_of(cx, &first, 2);
    assert_eq!(shown_and_signing_in(cx, &agent, 2), (false, true), "the window that takes it shows the same screen: the choice that was being gone through is not covered by the Thread");
    cx.update(|cx| assert!(agent.read(cx).panes[&2].chat.is_some(), "the Thread is made all the same, and waits behind the screen"));
    // The sign-in ends in the new window: the conversation is what is shown, as it is in any window.
    signs_in(cx, &agent, 2, false);
    assert_eq!(shown_and_signing_in(cx, &agent, 2), (true, false));
}

#[gpui_kit::test]
fn an_agent_that_signs_in_at_its_terminal_keeps_that_screen_when_its_window_gives_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    assert_eq!(shown_and_signing_in(cx, &agent, 2), (true, false), "taken out while it does not sign in, it shows the conversation there");
    signs_in(cx, &agent, 2, true);
    assert_eq!(shown_and_signing_in(cx, &agent, 2), (false, true));
    press_the_red_button(cx, agent_handle);
    assert_eq!(shown_and_signing_in(cx, &first, 2), (false, true), "back in the first window, the screen of the sign-in is still what is shown");
}
