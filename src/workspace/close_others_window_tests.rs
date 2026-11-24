//! `Close other panes` (b1618, Rex Beta's `pane.close_others`): the line of a pane's menu, after `Close pane`, and the palette's command end every pane of the tab but the one
//! they are of, the floats among them, as `Close other tabs` ends the tabs. The line is only where the pane has company; it asks first, as closing a tab does, where an agent works
//! or waits for an answer in a pane that would go, and the same press again once the question could be read closes them. GPUI's test window; what the line looks like is not pinned.

use super::float_window_tests::{open, run, with_a_float};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::popover_kit::click;
use super::*;
use crate::palette::{Choice, Command};
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::TestAppContext;
use std::time::Duration;

fn at() -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0))
}

/// What an agent that is at work says of itself, as a pane's terminal keeps it.
fn working() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: Some("Running tests".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The panes of the tab in front, tiled and floating, in the order the window keeps them.
fn panes(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.float.panes(&ws.tabs[ws.active])
    })
}

/// The keys of the last group of the menu `kind` of the pane `id`, as the model makes them: where Close pane is.
fn last_group(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId, kind: PaneMenuKind) -> Vec<String> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let menu = pane_menu_lines(kind, ws.pane_facts(id, kind, cx));
        menu.keys().last().map(|group| group.iter().map(|key| key.to_string()).collect()).unwrap_or_default()
    })
}

/// What the window said last on the pane that has the keyboard, where an ask is put.
fn said(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let id = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&id)?.note.as_ref().map(|note| note.text.clone())
    })
}

/// The question has been read: the press that comes now is the answer.
fn read(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<Workspace>) {
    run(cx, handle, view, |ws, _, _| ws.closing_pinned.age_for_test(Duration::from_secs(1)));
}

#[gpui_kit::test]
fn the_line_follows_close_pane_where_the_pane_has_company_and_a_pane_alone_has_none(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    for kind in [PaneMenuKind::Screen, PaneMenuKind::Head] {
        assert_eq!(last_group(cx, &view, 1, kind), ["close", "close-others"], "{kind:?}: a pane with company can close the others, and Close pane stays first of the two");
        assert_eq!(last_group(cx, &view, 4, kind), ["close"], "{kind:?}: a pane that is all its tab has has no other to close");
    }
}

#[gpui_kit::test]
fn the_line_ends_every_other_pane_of_the_tab_and_leaves_the_pane_it_is_of_and_the_other_tabs(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    run(cx, handle, &view, |ws, window, cx| ws.open_pane_menu(2, at(), window, cx));
    click(cx, handle, "pane-menu-", "pane-menu-close-others");
    super::float_window_tests::settle(cx, handle);
    assert_eq!(panes(cx, &view), vec![2], "the line closed the two others and kept the pane the menu is of");
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), 2, "the other tab is not touched");
        assert_eq!(ws.tabs[0].focused, 2, "and the keyboard is in the pane that was kept");
        assert!(ws.pane_menu.is_none(), "the menu is put away");
        assert!(ws.panes.contains_key(&4), "the pane of the other tab is still the window's");
    });
}

#[gpui_kit::test]
fn a_float_is_one_of_the_panes_and_goes_with_the_rest(cx: &mut TestAppContext) {
    // Pane 2 floats over pane 3 in the tab of 1, 3 and 2.
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| ws.close_other_panes(1, window, cx));
    assert_eq!(panes(cx, &view), vec![1], "the tiled pane that is kept stays alone: the float and the other pane are closed");
}

#[gpui_kit::test]
fn a_float_that_is_kept_stays_where_it_docks_beside_the_last_pane_that_leaves(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| ws.close_other_panes(2, window, cx));
    assert_eq!(panes(cx, &view), vec![2], "the pane that floated is the tab's one pane now");
}

#[gpui_kit::test]
fn an_agent_at_work_in_a_pane_that_would_go_asks_first_and_the_same_press_after_the_reading_closes_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    run(cx, handle, &view, |ws, _, cx| ws.panes[&3].terminal.update(cx, |terminal, _| terminal.status = Some(working())));
    run(cx, handle, &view, |ws, window, cx| ws.close_other_panes(1, window, cx));
    assert_eq!(panes(cx, &view), vec![1, 2, 3], "the first press asks and closes nothing");
    assert!(said(cx, &view).is_some_and(|asked| !asked.is_empty()), "the window says why it closed nothing");
    read(cx, handle, &view);
    run(cx, handle, &view, |ws, window, cx| ws.close_other_panes(1, window, cx));
    assert_eq!(panes(cx, &view), vec![1], "the same press after the reading closes the two");
}

#[gpui_kit::test]
fn the_pane_that_works_is_the_one_that_is_kept_asks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    run(cx, handle, &view, |ws, _, cx| ws.panes[&1].terminal.update(cx, |terminal, _| terminal.status = Some(working())));
    run(cx, handle, &view, |ws, window, cx| ws.close_other_panes(1, window, cx));
    assert_eq!(panes(cx, &view), vec![1], "a pane that works is not closed by the line that is its own: the others go on one press");
}

#[gpui_kit::test]
fn the_palette_lists_the_command_where_the_tab_has_company_and_runs_it_on_the_pane_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let listed = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::CloseOtherPanes)));
    assert!(listed(cx), "the tab of three panes has others to close");
    run(cx, handle, &view, |ws, window, cx| {
        ws.active = 1;
        ws.focus_current(window, cx);
    });
    assert!(!listed(cx), "the tab of one pane has none");
    run(cx, handle, &view, |ws, window, cx| {
        ws.active = 0;
        ws.tabs[0].focused = 3;
        ws.focus_current(window, cx);
        ws.run_command(Command::CloseOtherPanes, window, cx);
    });
    assert_eq!(panes(cx, &view), vec![3], "the command keeps the pane that has the keyboard");
}
