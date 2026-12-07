//! The `+2` that the second line of a tab ends with for the other panes going on in it (`Row::others`): which panes the window counts, that the pane that speaks for the tab is never one of
//! them, and where the list draws the figure. A window of GPUI's test platform with stand-in panes whose agents are set as the server tells them. No size, colour or word of the figure is read.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::sidebar as model;
use crate::testkit::small::status as agent;
use crate::wire::AgentState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const A: PaneId = 9401;
const B: PaneId = 9402;
const C: PaneId = 9403;
const D: PaneId = 9404;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window of 1000 x 700 with the vertical list's eye on and one tab of these panes, A in front.
fn open(cx: &mut TestAppContext, each: bool, panes: &[PaneId]) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let panes = panes.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &panes, "tab", window, cx);
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws.config.activity_each_process = each;
        ws.sidebar.activity = true;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view, clock)
}

/// What the server says of a pane: an agent in it that is at this, or none.
fn set(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, status: Option<AgentState>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = status.map(agent));
        workspace.update(cx, |_, cx| cx.notify());
    });
}

fn the_row(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> model::Row {
    cx.update(|cx| workspace.read(cx).sidebar_rows(cx).remove(0))
}

#[gpui_kit::test]
fn the_other_panes_going_on_are_counted_and_the_pane_that_speaks_for_the_tab_is_not_one_of_them(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, _clock) = open(cx, false, &[A, B, C, D]);
    set(cx, &workspace, A, Some(AgentState::Working));
    assert_eq!(the_row(cx, &workspace).others, 0, "one pane at work is the tab: there is no other");
    set(cx, &workspace, B, Some(AgentState::Working));
    assert_eq!(the_row(cx, &workspace).others, 1, "two panes at work: the one that speaks for the tab and one other");
    set(cx, &workspace, C, Some(AgentState::Waiting));
    let row = the_row(cx, &workspace);
    assert_eq!(row.look, rail::Look::Waiting, "what asks speaks for the tab");
    assert_eq!(row.others, 2, "and the two at work are the others");
    set(cx, &workspace, D, Some(AgentState::Done));
    assert_eq!(the_row(cx, &workspace).others, 2, "a pane that is done is not going on");
    set(cx, &workspace, A, Some(AgentState::Error));
    set(cx, &workspace, B, None);
    assert_eq!(the_row(cx, &workspace).others, 0, "a failed pane and a pane that is a shell again are not going on, and the one that asks speaks for the tab");
}

#[gpui_kit::test]
fn the_list_ends_the_second_line_with_the_figure_and_the_lines_of_the_busy_panes_say_the_panes_instead(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, false, &[A, B, C]);
    set(cx, &workspace, A, Some(AgentState::Working));
    set(cx, &workspace, B, Some(AgentState::Working));
    set(cx, &workspace, C, Some(AgentState::Working));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    let row = the_row(cx, &workspace);
    assert_eq!((row.others, model::others_words(&row).as_deref()), (2, Some("+2")));
    assert!(spots(cx, handle, "side-others-").contains_key("side-others-0"), "the figure is drawn at the end of the second line of the tab's row");
    // Where the switch gives each busy pane a line of its own, the row says nothing of the others: the lines do.
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.config.activity_each_process = true;
        cx.notify();
    }));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    let row = the_row(cx, &workspace);
    assert_eq!(model::each_of(&row).len(), 3, "a line for each busy pane");
    assert_eq!(model::others_words(&row), None);
    assert!(spots(cx, handle, "side-others-").is_empty(), "so no figure is drawn");
}
