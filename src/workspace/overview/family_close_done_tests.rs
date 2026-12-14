//! What the window does with `Close done` and `Review` in the head of the bar over a Manager's field (`build214` t2 and t4): the helpers that are done
//! are closed as a person closes each (and the Board's Closed block keeps them with Bring back: what the server records of a helper that is done when
//! it is closed is `End::Done`, pinned in `lineage/tests.rs`), the ones that ask or failed stay, and the window says how many it closed and where they are.
//! `Review` opens the Board with the Manager's own card under the keys. Real windows of GPUI's test platform, plain panes that say how they stand (no
//! program starts, no server is asked); only the Manager is a Thread, since the bar is its.

use super::super::answer_tests::told;
use super::super::trays::names_tests::{attach_seen_tab, pane_info, quiet_workspace, status_of};
use super::*;
use crate::chat_ui::ChatView;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the Manager's Thread in tab 0, in front, and a tab behind it for each of `states`, in the panes after the Manager's, each a helper of it
/// that stands as its state says. What a Thread has written is kept by the whole test process under its pane, so each test has panes of its own.
fn window_with(cx: &mut TestAppContext, manager: PaneId, states: &[AgentState]) -> Opened {
    let states: Vec<AgentState> = states.to_vec();
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let lead = pane_info(manager, "claude", Some(status_of(AgentState::Working, "Working", "lead the family", manager as u64)));
        attach_seen_tab(&mut ws, &lead, Some("manager"), window, cx);
        ws.session.set_manager(manager, true);
        for (at, state) in states.iter().enumerate() {
            let pane = manager + 1 + at as PaneId;
            let words = match state {
                AgentState::Waiting => "Needs approval: Run cargo test",
                AgentState::Error => "Build failed",
                _ => "Finished",
            };
            let helper = pane_info(pane, "claude", Some(status_of(*state, words, "Run the tests", pane as u64)));
            attach_seen_tab(&mut ws, &helper, Some(&format!("helper {at}")), window, cx);
            ws.session.set_parent_pane(pane, manager);
        }
        ws.active = 0;
        ws
    });
    let terminal = cx.update(|cx| opened.2.read(cx).panes[&manager].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told(manager), cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    ChatView::forget_told();
    popover_kit::open_chip(cx, opened.1, "chat-foot-chip-agents", "chat-family-card");
    opened
}

fn panes_of(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> Vec<PaneId> {
    let mut panes: Vec<PaneId> = cx.update(|cx| workspace.read(cx).panes.keys().copied().collect());
    panes.sort_unstable();
    panes
}

fn note_of(cx: &mut TestAppContext, (_, _, workspace): &Opened, pane: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).panes.get(&pane).and_then(|pane| pane.note.as_ref().map(|note| note.text.clone())))
}

#[gpui_kit::test]
fn close_done_closes_the_helpers_that_are_done_and_leaves_those_that_ask_or_failed_and_says_where_they_went(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 1400;
    let opened = window_with(cx, manager, &[Done, Waiting, Done, Error, Done]);
    assert_eq!(panes_of(cx, &opened), [1400, 1401, 1402, 1403, 1404, 1405], "the Manager and five helpers");
    popover_kit::click(cx, opened.1, "chat-family-", "chat-family-close-done");
    cx.run_until_parked();
    assert_eq!(panes_of(cx, &opened), [1400, 1402, 1404], "the three that are done are closed; the one that asks and the one that failed stay, and so does the Manager");
    assert_eq!(note_of(cx, &opened, manager).as_deref(), Some("Closed 3 workers. Bring them back on the Board."));
    let tabs = cx.update(|cx| opened.2.read(cx).tabs.len());
    assert_eq!(tabs, 3, "a helper in a tab of its own closes the tab, as its x does");
}

#[gpui_kit::test]
fn a_pane_that_was_in_the_list_and_is_not_done_any_more_is_not_closed(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 1420;
    let opened = window_with(cx, manager, &[Done, Done]);
    // One of the two helpers has started to work again between the drawing of the bar and the press.
    cx.update(|cx| {
        opened.2.update(cx, |ws, cx| {
            let terminal = ws.panes[&(manager + 2)].terminal.clone();
            terminal.update(cx, |terminal, _| {
                terminal.status = Some(status_of(Working, "Working", "again", 9));
            });
        })
    });
    cx.update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| ws.close_done_helpers(manager, &[manager + 1, manager + 2, 9999], window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(panes_of(cx, &opened), [1420, 1422], "the one that works again stays, and a pane number that is none of this Thread's is nobody's to close");
    assert_eq!(note_of(cx, &opened, manager).as_deref(), Some("Closed 1 worker. Bring them back on the Board."));
}

#[gpui_kit::test]
fn review_opens_the_board_with_the_managers_own_card_under_the_keys_and_does_not_shut_one_that_is_open(cx: &mut TestAppContext) {
    use AgentState::*;
    let manager = 1440;
    let opened = window_with(cx, manager, &[Done, Done, Done]);
    assert!(cx.update(|cx| opened.2.read(cx).overview.is_none()));
    popover_kit::click(cx, opened.1, "chat-family-", "chat-family-review");
    cx.run_until_parked();
    let (is_open, cursor) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.overview.is_some(), ws.overview.as_ref().map(|overview| overview.cursor))
    });
    assert!(is_open, "the Board is open");
    assert_eq!(cursor, Some(0), "the keys are on the card of the tab that holds the Manager's Thread, the head of the family");
    // The same call again moves nothing and shuts nothing.
    cx.update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| ws.review_family(manager, window, cx))).unwrap();
    assert!(cx.update(|cx| opened.2.read(cx).overview.is_some()), "a Board that is open stays open");
}
