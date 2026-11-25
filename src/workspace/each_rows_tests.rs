//! The lines of what each busy pane of a tab is doing, under the tab's name (`activity_each_process`, `build117` t2): what the switch changes and
//! what it leaves (a tab with one busy pane is the row it always was, and so is every row while the eye is off), where the lines stand, what a
//! press on one does, and the hostile cases (panes that finish one after another, a pane closed while a tab is carried over the lines, thirty
//! panes, a list of 200 points). A window of GPUI's test platform with stand-in panes whose agents are set as the server tells them.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots, window};
use super::sidebar::row_height;
use super::*;
use crate::sidebar as model;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const A: PaneId = 9101;
const B: PaneId = 9102;
const C: PaneId = 9103;
const D: PaneId = 9104;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window of 1000 x 700 with the vertical list's eye on, one tab for each of `tabs` (the first in front), and the switch as asked.
fn open(cx: &mut TestAppContext, each: bool, tabs: Vec<Vec<PaneId>>) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, panes) in tabs.iter().enumerate() {
            tab_of(&mut ws, panes, &format!("tab {n}"), window, cx);
        }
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

fn agent(state: AgentState) -> PaneStatus {
    PaneStatus {
        state,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// What the server says of a pane: an agent in it that is at this, or none.
fn set(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, status: Option<AgentState>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = status.map(agent));
        workspace.update(cx, |_, cx| cx.notify());
    });
}

fn work(cx: &mut TestAppContext, workspace: &Entity<Workspace>, panes: &[PaneId]) {
    for pane in panes {
        set(cx, workspace, *pane, Some(AgentState::Working));
    }
}

fn rows(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<model::Row> {
    cx.update(|cx| workspace.read(cx).sidebar_rows(cx))
}

/// The places of the rows that the list of what goes on has.
fn listed(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<usize> {
    let rows = rows(cx, workspace);
    let sections = model::sections(&rows, true, &[]);
    model::top_to_bottom(&rows, &sections)
}

/// The panes that the lines of the first row name, in order.
fn lines_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<PaneId> {
    let row = rows(cx, workspace).remove(0);
    model::each_of(&row).iter().map(|line| line.pane).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

/// Where a click and a key have settled: the list moves things with a clock of its own, stepped by hand.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

#[gpui_kit::test]
fn with_the_switch_off_a_tab_of_busy_panes_is_one_row_with_no_lines(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, false, vec![vec![A, B, C]]);
    work(cx, &workspace, &[A, B, C]);
    let row = rows(cx, &workspace).remove(0);
    assert!(row.each.is_empty(), "nothing is made for lines while the switch is off");
    assert_eq!(cx.update(|cx| workspace.read(cx).side_row_height(&row, cx)), row_height(true, false), "the row is the two lines it always was");
    assert_eq!(cx.update(|cx| workspace.read(cx).side_each_height(&row)), 0.0);
    let drawn = spots(cx, handle, "side-each");
    assert!(drawn.is_empty(), "no line is drawn with the switch off: {drawn:?}");
    assert!(spots(cx, handle, "side-tab-").contains_key("side-tab-0"), "the row itself is");
}

#[gpui_kit::test]
fn with_the_switch_on_each_busy_pane_has_a_line_in_the_order_of_the_layout(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, _clock) = open(cx, true, vec![vec![A, B, C]]);
    set(cx, &workspace, A, Some(AgentState::Working));
    set(cx, &workspace, B, Some(AgentState::Waiting));
    set(cx, &workspace, C, Some(AgentState::Done));
    let row = rows(cx, &workspace).remove(0);
    let lines = model::each_of(&row);
    assert_eq!(lines.iter().map(|line| line.pane).collect::<Vec<_>>(), [A, B, C], "one line for each pane, as the panes stand in the tab");
    assert_eq!(lines.iter().map(|line| line.words.as_str()).collect::<Vec<_>>(), ["Working", "Needs you", "Done"]);
    assert_eq!(
        lines.iter().map(|line| line.status).collect::<Vec<_>>(),
        [Some(mark::Status::Working), Some(mark::Status::Needs), None],
        "the dot of each is the dot of its own pane: the one that finished and was seen has none"
    );
    let title = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.agents(cx).first().map(|agent| agent.title().to_string())
    });
    assert!(lines.iter().all(|line| Some(&line.title) == title.as_ref() && !line.title.is_empty()), "what each pane is, is its agent's name");
    assert_eq!(lines.iter().map(|line| line.focused).collect::<Vec<_>>(), [true, false, false], "the pane that has the keyboard is the first");
    assert!(row.front, "and the tab is the one in front");
    let (row_alone, line) = cx.update(|cx| (workspace.read(cx).side_row_height(&row, cx), Workspace::each_line_height()));
    assert_eq!(row_alone, row_height(false, false), "the tab is its name on one line, the lines are under it");
    assert!(near(cx.update(|cx| workspace.read(cx).side_each_height(&row)), 3.0 * line), "and the group is as tall as its lines");
}

#[gpui_kit::test]
fn a_tab_with_one_busy_pane_is_the_row_it_always_was_with_the_switch_on(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, true, vec![vec![A, B, C]]);
    work(cx, &workspace, &[A]);
    let row = rows(cx, &workspace).remove(0);
    assert!(model::each_of(&row).is_empty(), "one busy pane has no lines");
    assert_eq!(cx.update(|cx| workspace.read(cx).side_row_height(&row, cx)), row_height(true, false));
    assert_eq!(cx.update(|cx| workspace.read(cx).side_each_height(&row)), 0.0);
    assert_eq!(row.second, "Working", "its pane speaks for it on the second line, as it did");
    let drawn = spots(cx, handle, "side-each");
    assert!(drawn.is_empty(), "no line is drawn: {drawn:?}");
}

#[gpui_kit::test]
fn the_full_list_has_no_lines_whose_rows_are_one_line_each_and_the_switch_waits_for_the_eye(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, true, vec![vec![A, B, C]]);
    work(cx, &workspace, &[A, B, C]);
    assert_eq!(lines_of(cx, &workspace), [A, B, C], "with the eye on the tab has its lines");
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.sidebar.activity = false;
        cx.notify();
    }));
    let row = rows(cx, &workspace).remove(0);
    assert!(row.each.is_empty(), "the list of every tab keeps its row as it is");
    let drawn = spots(cx, handle, "side-each");
    assert!(drawn.is_empty(), "and draws no line: {drawn:?}");
}

#[gpui_kit::test]
fn the_lines_stand_under_the_name_of_their_tab_one_after_another_and_inside_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, true, vec![vec![A, B, C]]);
    work(cx, &workspace, &[A, B, C]);
    // Mended to the new fact (b3336): a group of lines opens over a short time, so the list is read after it has.
    settle(cx, handle);
    let boxes = spots(cx, handle, "side-");
    let (tab, group) = (boxes["side-tab-0"], boxes["side-each-0"]);
    let line = cx.update(|_| Workspace::each_line_height());
    assert!(group[1] >= tab[1] + tab[3] - 0.6, "the group is under the row's name: {tab:?} {group:?}");
    assert!(near(group[3], 3.0 * line), "three lines make a group three lines tall: {group:?}");
    let mut last: Option<[f32; 4]> = None;
    for n in 0..3 {
        let at = boxes[&format!("side-each-0-{n}")];
        assert!(near(at[3], line), "each line is the height of a row of one line: {at:?}");
        assert!(at[0] >= tab[0] - 0.6 && at[0] + at[2] <= tab[0] + tab[2] + 0.6, "line {n} is inside the row's width: {tab:?} {at:?}");
        if let Some(before) = last {
            assert!(near(at[1], before[1] + before[3]), "line {n} follows the one before it with no gap: {before:?} {at:?}");
        } else {
            assert!(near(at[1], group[1]), "the first line starts the group");
        }
        last = Some(at);
    }
}

#[gpui_kit::test]
fn a_press_on_a_line_brings_its_tab_to_the_front_and_gives_that_pane_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, true, vec![vec![D], vec![A, B, C]]);
    work(cx, &workspace, &[A, B, C]);
    // Mended to the new fact (b3336): a group of lines opens over a short time, so the list is read after it has.
    settle(cx, handle);
    assert_eq!(cx.update(|cx| workspace.read(cx).active), 0, "the first tab is in front");
    click(cx, handle, "side-each-", "side-each-1-1");
    settle(cx, handle);
    let (active, focused) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.active, ws.tabs[1].focused)
    });
    assert_eq!((active, focused), (1, B), "the press picked the tab and the pane of its line, not the first pane");
    click(cx, handle, "side-each-", "side-each-1-2");
    settle(cx, handle);
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs[1].focused), C, "a press on a line of the tab in front only moves the keyboard");
    let line = rows(cx, &workspace).remove(1);
    assert_eq!(model::each_of(&line).iter().map(|line| line.focused).collect::<Vec<_>>(), [false, false, true]);
}

#[gpui_kit::test]
fn panes_that_finish_one_after_another_take_their_lines_with_them_and_the_last_one_leaves_a_row(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, true, vec![vec![A, B, C], vec![D]]);
    work(cx, &workspace, &[A, B, C]);
    // Mended to the new fact (b3336): a group of lines opens over a short time, so the list is read after it has.
    settle(cx, handle);
    assert_eq!(lines_of(cx, &workspace), [A, B, C]);
    set(cx, &workspace, C, None);
    assert_eq!(lines_of(cx, &workspace), [A, B], "the one that ended has no line");
    assert!(spots(cx, handle, "side-each-0-").contains_key("side-each-0-1"), "the two that are left are drawn");
    set(cx, &workspace, B, None);
    let row = rows(cx, &workspace).remove(0);
    assert!(model::each_of(&row).is_empty(), "one busy pane is the row it always was");
    assert_eq!((row.agents, row.second.as_str()), (1, "Working"), "and it says its pane on the second line");
    assert_eq!(cx.update(|cx| workspace.read(cx).side_row_height(&row, cx)), row_height(true, false));
    // Mended to the new fact (b3336): the lines of the panes that stopped fade and close for a moment before they are gone, so the list is drawn again after the glide has ended.
    settle(cx, handle);
    let drawn = spots(cx, handle, "side-each");
    assert!(drawn.is_empty(), "no line stands under it any more: {drawn:?}");
    set(cx, &workspace, A, None);
    assert_eq!(listed(cx, &workspace), Vec::<usize>::new(), "nothing goes on in the tab: it leaves the list");
}

#[gpui_kit::test]
fn a_pane_closed_while_a_tab_is_carried_over_the_lines_leaves_the_list_whole(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, true, vec![vec![A, B, C], vec![D]]);
    work(cx, &workspace, &[A, B, C]);
    // Mended to the new fact (b3336): a group of lines opens over a short time, so the list is read after it has.
    settle(cx, handle);
    let (over, carried) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.tabs[0].id, ws.tabs[1].id)
    });
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.hook_over(carried, over, 0, true, 1.0, cx)));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_by_id(B, window, cx))).expect("the window is open");
    assert_eq!(lines_of(cx, &workspace), [A, C], "the pane that was closed has no line");
    let drawn = spots(cx, handle, "side-each-0-");
    assert!(drawn.contains_key("side-each-0-1") && !drawn.contains_key("side-each-0-2"), "the list draws what is left: {:?}", drawn.keys());
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.hook_over(carried, over, 0, false, 1.0, cx)));
    settle(cx, handle);
    assert_eq!(lines_of(cx, &workspace), [A, C]);
}

#[gpui_kit::test]
fn thirty_busy_panes_are_thirty_lines_that_stand_one_under_the_other(cx: &mut TestAppContext) {
    let panes: Vec<PaneId> = (9200..9230).collect();
    let (_guard, handle, workspace, _clock) = open(cx, true, vec![panes.clone()]);
    work(cx, &workspace, &panes);
    // Mended to the new fact (b3336): a group of lines opens over a short time, so the list is read after it has.
    settle(cx, handle);
    assert_eq!(lines_of(cx, &workspace), panes, "a line for each, in order");
    let row = rows(cx, &workspace).remove(0);
    let line = cx.update(|_| Workspace::each_line_height());
    assert!(near(cx.update(|cx| workspace.read(cx).side_each_height(&row)), 30.0 * line), "the group is as tall as thirty lines");
    let boxes = spots(cx, handle, "side-each-0-");
    assert_eq!(boxes.len(), 30, "every line is drawn once, none is dropped for the list's length: {}", boxes.len());
    let (first, last) = (boxes["side-each-0-0"], boxes["side-each-0-29"]);
    assert!(near(last[1] - first[1], 29.0 * line), "the last stands 29 lines under the first: {first:?} {last:?}");
}

#[gpui_kit::test]
fn a_list_of_two_hundred_points_keeps_every_line_inside_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, true, vec![vec![A, B, C]]);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.sidebar.width = Some(200.0)));
    work(cx, &workspace, &[A, B, C]);
    // Mended to the new fact (b3336): a group of lines opens over a short time, so the list is read after it has.
    settle(cx, handle);
    let boxes = spots(cx, handle, "side-");
    let tab = boxes["side-tab-0"];
    assert!(tab[2] <= 201.0, "the list is as narrow as it was asked: {tab:?}");
    for n in 0..3 {
        let at = boxes[&format!("side-each-0-{n}")];
        assert!(at[0] >= tab[0] - 0.6 && at[0] + at[2] <= tab[0] + tab[2] + 0.6, "line {n} is inside the row: {tab:?} {at:?}");
        assert!(at[2] > 80.0, "and has room for a word or two: {at:?}");
    }
}

#[gpui_kit::test]
fn a_program_that_runs_in_a_pane_is_a_line_with_the_other_switch_on_beside_the_agent(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace, _clock) = open(cx, true, vec![vec![A, B], vec![D]]);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.activity_idle = true));
    work(cx, &workspace, &[A]);
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&B].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.process = Some("cargo".to_string()));
    });
    let tick = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.idle_tick(window, cx))).expect("the window is open");
    };
    tick(cx);
    assert_eq!(lines_of(cx, &workspace), Vec::<PaneId>::new(), "a program that has only begun is no process, and one agent is one busy pane");
    crate::widgets::advance_clock(Duration::from_secs(10));
    tick(cx);
    assert_eq!(lines_of(cx, &workspace), [A, B], "ten seconds on, the program has its line beside the agent's");
    let row = rows(cx, &workspace).remove(0);
    let lines = model::each_of(&row);
    assert_eq!((lines[1].title.as_str(), lines[1].words.as_str(), lines[1].status), ("cargo", "Running", None));
    assert_eq!(lines[0].words, "Working");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_palette_command_writes_the_other_of_the_two_and_is_listed_as_on_when_it_is(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let (_guard, _handle, workspace, _clock) = open(cx, false, vec![vec![A]]);
    let says = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Pick>::new()));
    let seen = says.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                seen.borrow_mut().push(pick.clone());
            }
        })
    });
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_each_process(cx)));
    assert_eq!(*says.borrow(), [Pick::ActivityEachProcess(true)], "off is turned on");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.activity_each_process = true));
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_each_process(cx)));
    assert_eq!(says.borrow().last(), Some(&Pick::ActivityEachProcess(false)), "on is turned off");
    // Mended to the new fact (r149): no title starts with `Toggle` (build104 t2, `palette/state_titles_tests.rs`); the row says the state a press goes to.
    assert_eq!(Command::ToggleEachProcess.title(), "Enable each process in tabs");
    assert_eq!(Command::ToggleEachProcess.title_while_on(), Some("Disable each process in tabs"));
    assert!(Command::ALL.contains(&Command::ToggleEachProcess));
    assert_eq!(Command::ToggleEachProcess.shortcut(), None, "a command of the palette alone has no key");
}

#[test]
fn the_height_of_a_group_is_a_line_for_each_pane() {
    assert_eq!(super::each_rows::group_height(0, 32.0), 0.0);
    assert_eq!(super::each_rows::group_height(2, 32.0), 64.0);
    assert_eq!(super::each_rows::group_height(30, 28.0), 840.0);
}
