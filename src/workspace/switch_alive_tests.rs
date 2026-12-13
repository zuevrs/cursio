//! A switch to a Thread whose adapter is alive starts nothing. The Thread is in a tab of the window and its program is running: going to its tab, from another and back, asks no program to be
//! made, ends none and has no adapter held beside it, however often the window is looked at after; the pane, and the terminal that shows it, are the very ones that it had. (What a switch between a Thread and the agent's own screen
//! starts is a new program by design, one for each press: `forms.rs`; and a session that a pane already has open is brought to the front by the one search and not opened again:
//! `card::session_search_route_tests`.) The panes are stand-ins that are told what a Thread says when it is up; no program runs.

use crate::chat::Event;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// The window is the one in front for as long as this lives (an adapter is held only for a window that is).
struct Front;

impl Front {
    fn is_here() -> Front {
        crate::notify::pretend_active(Some(true));
        Front
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// What a Thread of an agent says when it is up and waits for words.
fn up(pane: PaneId) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("alive-{pane}")) }]
}

fn hear(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
}

/// What a switch could have started or ended, as the window knows it, in words: which panes there are and the terminal of each, what is held and lent as an adapter, and how many tabs.
fn standing(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    workspace.read_with(cx, |ws, _| {
        let mut panes: Vec<(PaneId, gpui_kit::EntityId)> = ws.panes.iter().map(|(id, pane)| (*id, pane.terminal.entity_id())).collect();
        panes.sort_by_key(|(id, _)| *id);
        format!("panes {panes:?}, adapters {:?}, {} tabs", ws.warm.held_and_lent(), ws.tabs.len())
    })
}

/// To the tab, and then a few seconds and one look of the timer that holds adapters ready: what it would start for a window that is quiet.
fn go_to_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ix: usize) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
    widgets::advance_clock(Duration::from_secs(3));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.look_after_warm_adapters(window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_switch_to_the_tab_of_a_thread_whose_adapter_is_alive_starts_nothing_and_leaves_its_pane_as_it_was(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91], "alive one", window, cx);
        tab_of(&mut ws, &[92], "alive two", window, cx);
        tab_of(&mut ws, &[93], "alive three", window, cx);
        ws.active = 0;
        ws.in_front = true;
        ws.ask_for_warm_adapters(true);
        ws.warm.settle_first_thread();
        ws
    });
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    for pane in [91, 92, 93] {
        hear(cx, &workspace, pane, &up(pane));
    }
    let before = standing(cx, &workspace);
    assert!(before.ends_with(", 3 tabs"), "the three Threads are here: {before}");

    // To each tab, away and back, and to the one it is on: the Threads are alive, so no switch has anything to start.
    for ix in [1, 2, 0, 2, 2, 1, 0, 0] {
        go_to_tab(cx, handle, &workspace, ix);
    }
    assert_eq!(standing(cx, &workspace), before, "the same panes with the same terminals, no adapter asked for, held or taken, and no tab made or lost");
    for pane in [91, 92, 93] {
        let alive = workspace.read_with(cx, |ws, cx| ws.panes[&pane].terminal.read(cx).chat().is_some_and(|log| log.ready && !log.over));
        assert!(alive, "the Thread of pane {pane} is up, and is not told to start again");
    }
}
