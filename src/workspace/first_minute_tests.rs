//! The first minute of a person who has no agent installed and no project: what the window decides to show, walked over the real functions that decide it, from the window with nothing to restore to
//! the first Thread. The walk ends at a Thread whose one step is in sight and does what the last line of the list of agents does, and no press that is meant for the first screen is spent on a list
//! that stands under it.

use super::first_thread_tests::opened;
use super::*;
use crate::chat_ui::agent_list;
use crate::config::NewTabOpens;
use crate::empty_steps::{self, Does, Empty};
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// The first tab of the window and what it holds: the pane, and whether it is a Thread with no agent in it.
fn first_tab(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> (PaneId, bool) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let pane = ws.tabs[0].focused;
        (pane, ws.panes[&pane].terminal.read(cx).chat().is_some_and(|log| log.agentless))
    })
}

#[gpui_kit::test]
fn with_no_agent_and_no_project_the_first_minute_ends_at_a_thread_that_offers_the_one_step(cx: &mut TestAppContext) {
    // The first window has nothing to restore and no agent that can be started (the one the config names is nowhere); its folder is the home folder, which is no project.
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", "no-such-agent-anywhere-1214")]);
    let (pane, agentless) = first_tab(&workspace, cx);
    assert!(agentless, "the first tab is a Thread that has no agent, not a shell and not a blank page");
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs.len()), 1, "one tab, and no second screen is made before it");

    // The first screen comes over it: whatever list stands open under the card is put away, so that the first press of Continue is not spent on it.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let at = ws.head_door_at(pane);
            ws.open_agents_door(pane, at, window, cx);
            assert!(ws.pane_menu.is_some(), "a list of the Thread's agents stands open");
            ws.make_way_for_a_card(window, cx);
            assert!(ws.pane_menu.is_none(), "and a card that comes over the window takes it away");
        })
    })
    .unwrap();

    // The Thread's one step is the last line of the list of agents: the chip of the empty Thread and that line are one thing (`chat-agent-add`), which opens the Agents page and starts nothing.
    let step = empty_steps::pair(Empty::ThreadNoAgent).step.expect("a Thread with no agent has a step");
    assert!(matches!(step.does, Does::Door("chat-agent-add")), "{:?}", step.does);
    let heard: Rc<RefCell<usize>> = Rc::default();
    let _listening = cx.update(|cx| {
        let heard = heard.clone();
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if matches!(event, WorkspaceEvent::AgentCatalogue) {
                *heard.borrow_mut() += 1;
            }
        })
    });
    let panes_before = cx.update(|cx| workspace.read(cx).panes.keys().copied().collect::<Vec<_>>());
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.pick_agent_with(pane, agent_list::ADD_AGENT, None, false, false, window, cx))).unwrap();
    assert_eq!(*heard.borrow(), 1, "the step asks the window for the Agents page, once");
    assert_eq!(cx.update(|cx| workspace.read(cx).panes.keys().copied().collect::<Vec<_>>()), panes_before, "nothing was opened or closed by it");
    assert_eq!(first_tab(&workspace, cx), (pane, true), "and the person is still in the Thread that has no agent: the minute ends there, with the step in sight");
}
