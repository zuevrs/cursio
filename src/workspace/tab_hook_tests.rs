//! The window tests of a tab carried over the list of the tabs (`tab_hook.rs`), one for each moment of the design: the pointer picks the tab
//! up, rests over a Manager before and after the hold, over a shell, over the tab itself and over its own Manager, in the gap, and the drop
//! that moves, adds, makes a Manager and adds. A window of GPUI's test platform holds a workspace whose panes are stand-ins (a closed
//! session, nothing is spawned); an agent is a pane whose terminal says `claude` is in front, and the server's answers (`News::Parent`,
//! `News::Refused`) are told to the window by hand.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;
use std::cell::Cell;
use std::rc::Rc;

type Opened = (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs `tabs`, each a row of the panes it names, the first in front. The panes of `agents` run an agent.
fn open(cx: &mut TestAppContext, size: (f32, f32), tabs: &[&[PaneId]], agents: &[PaneId]) -> Opened {
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|ids| ids.to_vec()).collect();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (ix, ids) in tabs.iter().enumerate() {
            tab_of(&mut ws, ids, &format!("tab {ix}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws
    });
    cx.update(|cx| {
        for pane in agents {
            workspace.read(cx).panes[pane].terminal.clone().update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        }
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(size.0), gpui_kit::px(size.1)));
        window.bounds_changed(cx);
        workspace.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    (guard, handle, workspace)
}

/// How many times the workspace asked to be drawn again, from now on.
fn draws(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<Cell<usize>> {
    let count = Rc::new(Cell::new(0));
    let seen = count.clone();
    cx.update(|cx| cx.observe(workspace, move |_, _| seen.set(seen.get() + 1)).detach());
    count
}

/// The pointer is over the row at `at` of the list, `rel` down it, and the tab at `from` is carried.
fn over(cx: &mut TestAppContext, opened: &Opened, from: usize, at: usize, rel: f32) {
    let (_, handle, workspace) = opened;
    cx.update_window(*handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let (carried, tab) = (ws.tabs[from].id, ws.tabs[at].id);
            ws.hook_over(carried, tab, at, true, rel, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
}

/// The pointer is not in the row at `at` any more.
fn out_of(cx: &mut TestAppContext, opened: &Opened, from: usize, at: usize) {
    let (_, handle, workspace) = opened;
    cx.update_window(*handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let (carried, tab) = (ws.tabs[from].id, ws.tabs[at].id);
            ws.hook_over(carried, tab, at, false, 0.5, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
}

/// Where the pointer rests, as the window keeps it.
fn resting(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Over> {
    cx.update(|cx| workspace.read(cx).sidebar.carry.as_ref().and_then(|carry| carry.over))
}

#[gpui_kit::test]
fn the_row_that_has_the_pointer_says_where_it_rests_and_the_row_it_left_says_it_is_gone(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9101], &[9102], &[9103]], &[]);
    over(cx, &opened, 0, 1, 0.3);
    let rest = resting(cx, &opened.2).expect("the pointer is on the second row");
    assert_eq!((rest.at, rest.rel, rest.armed), (1, 0.3, false));
    assert!(rest.since.is_some(), "0.3 down a row is its middle: the hold has begun");
    // Every row hears every move: the others say they do not hold the pointer, and the one that rests keeps it.
    out_of(cx, &opened, 0, 2);
    assert_eq!(resting(cx, &opened.2).map(|over| over.at), Some(1));
    out_of(cx, &opened, 0, 1);
    assert_eq!(resting(cx, &opened.2), None, "the row that had it says it is gone");
}

#[gpui_kit::test]
fn the_gap_of_a_row_has_no_clock_and_the_middle_has_one(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9111], &[9112], &[9113]], &[]);
    over(cx, &opened, 0, 1, 0.05);
    assert_eq!(resting(cx, &opened.2).map(|over| over.since), Some(None), "the top fifth is the gap");
    over(cx, &opened, 0, 1, 0.5);
    let started = resting(cx, &opened.2).and_then(|over| over.since).expect("the middle has a clock");
    // Moving about in the middle keeps it.
    over(cx, &opened, 0, 1, 0.7);
    assert_eq!(resting(cx, &opened.2).and_then(|over| over.since), Some(started));
    // Into the gap and back: a new clock.
    over(cx, &opened, 0, 1, 0.95);
    assert_eq!(resting(cx, &opened.2).map(|over| over.since), Some(None));
    over(cx, &opened, 0, 1, 0.5);
    assert_ne!(resting(cx, &opened.2).and_then(|over| over.since), Some(started));
}

#[gpui_kit::test]
fn a_pointer_that_rests_in_the_middle_is_drawn_again_once_when_the_hold_ends(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9121], &[9122], &[9123]], &[]);
    over(cx, &opened, 0, 1, 0.5);
    let drawn = draws(cx, &opened.2);
    // More moves inside the middle: no second timer, and nothing drawn but what the moves are.
    over(cx, &opened, 0, 1, 0.45);
    over(cx, &opened, 0, 1, 0.55);
    let by_moves = drawn.get();
    cx.executor().advance_clock(HOLD / 2);
    cx.run_until_parked();
    assert_eq!(drawn.get(), by_moves, "nothing is due before the hold is over");
    cx.executor().advance_clock(HOLD);
    cx.run_until_parked();
    assert_eq!(drawn.get(), by_moves + 1, "the end of the hold is drawn, once");
    cx.executor().advance_clock(HOLD * 3);
    cx.run_until_parked();
    assert_eq!(drawn.get(), by_moves + 1, "and not again");
}

#[gpui_kit::test]
fn a_hold_that_was_left_is_not_drawn_when_its_time_comes(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9131], &[9132], &[9133]], &[]);
    over(cx, &opened, 0, 1, 0.5);
    // The pointer goes down to the next row before the time is up.
    over(cx, &opened, 0, 2, 0.95);
    let drawn = draws(cx, &opened.2);
    cx.executor().advance_clock(HOLD * 2);
    cx.run_until_parked();
    assert_eq!(drawn.get(), 0, "the clock that was stopped draws nothing");
}

#[gpui_kit::test]
fn the_hold_is_over_by_the_clock_of_the_window_when_the_pointer_has_not_moved(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9141], &[9142]], &[]);
    over(cx, &opened, 0, 1, 0.5);
    let rest = resting(cx, &opened.2).expect("rests");
    let now = widgets::now();
    assert!(!rest.armed_at(now), "it has only begun");
    widgets::advance_clock(HOLD);
    assert!(rest.armed_at(widgets::now()), "the clock of the window has gone past the hold");
}

#[gpui_kit::test]
fn a_new_carry_forgets_the_rest_of_the_one_before(cx: &mut TestAppContext) {
    let opened = open(cx, (1320.0, 836.0), &[&[9151], &[9152], &[9153]], &[]);
    over(cx, &opened, 0, 1, 0.5);
    assert!(resting(cx, &opened.2).is_some());
    // Another tab is carried now: the pointer that rested for the first one rests for none.
    out_of(cx, &opened, 2, 0);
    assert_eq!(resting(cx, &opened.2), None);
    cx.update(|cx| assert_eq!(opened.2.read(cx).sidebar.carry.as_ref().map(|carry| carry.tab), opened.2.read(cx).tabs.get(2).map(|tab| tab.id)));
}
