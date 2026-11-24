//! The funnel of the Sessions list asks for the agents by how they stand (b3710): the ones that need the person, the ones at work, the ones that finished and were not looked
//! at, and the rest (an agent that is quiet, and every session that is over).

use super::session_archive_tests::{past, settle, ROOT};
use super::session_flat_tests::panel_at_work;
use super::session_read_tests::say;
use super::*;
use crate::wire::AgentState;
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The panes that have a row at work (by their numbers: the rows stand in the order of how urgent they are, and these are told apart by what they are) and how many sessions
/// that are over are listed: what the window walks and counts.
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Vec<PaneId>, usize) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let root = ws.sessions_root().expect("the panel is of a folder");
            let mut panes: Vec<PaneId> = ws.running_shown(&root, cx).into_iter().map(|line| line.agent.key.1).collect();
            panes.sort_unstable();
            (panes, ws.shown_earlier_rows(&root, cx).len())
        })
    })
}

/// A line of the funnel's menu, pressed: the funnel is opened first.
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &str) {
    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "session", line);
    settle(cx, handle);
}

/// Words typed in the field of the head, as the person's own.
pub(super) fn type_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, words: &str) {
    spots(cx, handle, "session-");
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.filter_field().cloned().expect("the panel has its filter");
        field.update(cx, |field, cx| field.preset(words, window, cx));
        view.update(cx, |_, cx| cx.notify());
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// Three agents, one in each state that a row can say, and one session that is over: the first works, the second asks, the third finished and nobody looked.
fn three_and_one(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let opened = panel_at_work(cx, &[("Works", "Claude"), ("Asks", "Claude"), ("Finished", "Claude")], vec![past("doing-1", "An earlier session", 30)]);
    say(cx, &opened.2, 2, AgentState::Waiting);
    say(cx, &opened.2, 3, AgentState::Done);
    settle(cx, opened.1);
    opened
}

#[gpui_kit::test]
fn the_funnel_keeps_the_agents_that_stand_as_it_was_asked_and_the_sessions_that_are_over_are_the_rest(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three_and_one(cx);
    assert_eq!(listed(cx, &view), (vec![1, 2, 3], 1), "nothing asked for: every row");

    choose(cx, handle, "sessions-state-asks");
    // Mended to the new fact (b3723): the agent in front keeps its row whatever chip is on, so the first, which works and is in front, stands beside the one that asks.
    assert_eq!(listed(cx, &view), (vec![1, 2], 0), "the one that needs the person, and the agent in front; a session that is over needs nobody");
    choose(cx, handle, "sessions-state-works");
    assert_eq!(listed(cx, &view), (vec![1, 2], 0), "the states chosen add up, as the agents' chips do");
    choose(cx, handle, "sessions-state-asks");
    assert_eq!(listed(cx, &view), (vec![1], 0), "a line pressed again lets go of its state");
    choose(cx, handle, "sessions-state-works");
    assert_eq!(listed(cx, &view), (vec![1, 2, 3], 1), "no state chosen is all of them");

    choose(cx, handle, "sessions-state-unseen");
    // Mended to the new fact (b3723): the agent in front stays.
    assert_eq!(listed(cx, &view), (vec![1, 3], 0), "the one that finished and was not looked at, and the agent in front");
    choose(cx, handle, "sessions-state-unseen");
    choose(cx, handle, "sessions-state-rest");
    assert_eq!(listed(cx, &view), (vec![1], 1), "the rest: the sessions that are over, no agent here is quiet, and the agent in front stays");
}

#[gpui_kit::test]
fn an_agent_that_is_quiet_is_of_the_rest_and_one_that_was_marked_as_unread_is_one_that_was_not_seen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_at_work(cx, &[("Works", "Claude"), ("Quiet", "Claude")], vec![past("doing-2", "An earlier session", 30)]);
    // The second agent is a Thread that has said nothing since it began: a quiet one.
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&2].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.status = None;
            let hello = crate::chat::Event::Hello { who: "Claude Code".into(), cwd: ROOT.into(), ready: true, session: Some("quiet-1".into()) };
            terminal.hears(&[crate::chat::Event::Reset, hello], cx);
        });
    });
    cx.run_until_parked();
    settle(cx, handle);
    assert_eq!(listed(cx, &view).0, [1, 2], "both have a row");
    choose(cx, handle, "sessions-state-rest");
    // Mended to the new fact (b3723): the agent in front keeps its row whatever chip is on.
    assert_eq!(listed(cx, &view), (vec![1, 2], 1), "a quiet agent is of the rest, with the sessions that are over, and the agent in front stays");
    choose(cx, handle, "sessions-state-rest");
    // Marked for a look (Mark as unread), it is one that was not seen.
    cx.update(|cx| view.update(cx, |ws, _| ws.panes.get_mut(&2).expect("the pane").attention = true));
    choose(cx, handle, "sessions-state-unseen");
    assert_eq!(listed(cx, &view), (vec![1, 2], 0), "it is among those that were not looked at, and the agent in front stays");
}