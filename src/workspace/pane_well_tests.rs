//! The well of the panes of a tab (`b3340`): a tab of two panes or more has a chevron at the end of its row, under the pointer, that unfurls a line for every
//! pane of it under the row, a pane at rest too, in either list; a press on a line picks the pane, the x of a line under the pointer closes that pane, and a
//! second press on the chevron puts the lines away. A window of GPUI's test platform with stand-in panes.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, click_at, spots, window};
use super::tab_list_rows_tests::{agent, middle_of, point_at, set};
use super::*;
use crate::sidebar as model;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test gives a pane.
const ONE: PaneId = 9661;
const TWO: PaneId = 9662;
const THREE: PaneId = 9663;
const SOLO: PaneId = 9664;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window of 1000 x 700 with the vertical list and two tabs: the first of three panes, in front, the second of one. `eye` is whether the list is the eye's.
fn opened(cx: &mut TestAppContext, eye: bool) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[ONE, TWO, THREE], "tab 0", window, cx);
        tab_of(&mut ws, &[SOLO], "tab 1", window, cx);
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws.sidebar.activity = eye;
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

/// Where a press and a key have settled: the list moves things with a clock of its own, stepped by hand.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The names of the controls of a frame drawn now that begin with `prefix`.
fn names(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> Vec<String> {
    spots(cx, handle, prefix).into_keys().collect()
}

/// The pointer is put on the row of the tab at `ix`.
fn on_row(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) {
    let (x, y) = middle_of(cx, handle, &format!("side-tab-{ix}"));
    point_at(cx, handle, x, y);
}

#[gpui_kit::test]
fn a_tab_of_several_panes_has_the_chevron_under_the_pointer_and_a_tab_of_one_pane_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = opened(cx, false);
    assert_eq!(names(cx, handle, "side-unfurl-"), Vec::<String>::new(), "at rest no row has the chevron");
    on_row(cx, handle, 1);
    assert_eq!(names(cx, handle, "side-unfurl-"), Vec::<String>::new(), "a tab of one pane has none to unfurl");
    on_row(cx, handle, 0);
    assert_eq!(names(cx, handle, "side-unfurl-"), ["side-unfurl-0"], "the tab of three panes has it, and the pointer is on it");
    point_at(cx, handle, 900.0, 600.0);
    assert_eq!(names(cx, handle, "side-unfurl-"), Vec::<String>::new(), "the pointer is away and so is the chevron");
}

#[gpui_kit::test]
fn a_press_on_the_chevron_lists_every_pane_under_the_row_and_a_second_press_puts_them_away(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = opened(cx, false);
    let before = spots(cx, handle, "side-tab-");
    assert!(names(cx, handle, "side-each").is_empty(), "no line stands under a row of the full list to begin with");
    on_row(cx, handle, 0);
    click(cx, handle, "side-unfurl-", "side-unfurl-0");
    // Mended to the new fact (b3336): a group of lines opens over a short time, so the list is read after it has.
    settle(cx, handle);
    let boxes = spots(cx, handle, "side-");
    let (row, next) = (boxes["side-tab-0"], boxes["side-tab-1"]);
    let lines: Vec<[f32; 4]> = (0..3).map(|n| boxes[&format!("side-each-0-{n}")]).collect();
    assert_eq!(names(cx, handle, "side-each-0-").len(), 3, "a line for each of the three panes, quiet ones too: nothing is busy here");
    assert!(lines[0][1] >= row[1] + row[3] - 0.6, "the first line is under the row: {row:?} {:?}", lines[0]);
    assert!(lines.windows(2).all(|pair| pair[1][1] > pair[0][1]), "the lines go down in the order of the layout: {lines:?}");
    let line = Workspace::each_line_height();
    assert!(next[1] >= before["side-tab-1"][1] + 3.0 * line - 0.6, "the row after goes down by the three lines: {:?} then {next:?}", before["side-tab-1"]);
    assert_eq!(names(cx, handle, "side-unfurl-"), ["side-unfurl-0"], "the chevron stays, for it is how the lines are put away");
    click(cx, handle, "side-unfurl-", "side-unfurl-0");
    // Mended to the new fact (b3336): the lines glide shut as they glide open, so the list is read after they have.
    settle(cx, handle);
    assert!(names(cx, handle, "side-each").is_empty(), "a second press puts the lines away");
    assert_eq!(spots(cx, handle, "side-tab-")["side-tab-1"], before["side-tab-1"], "and the rows are where they were");
}

#[gpui_kit::test]
fn the_lines_of_the_well_are_the_same_in_the_list_of_what_goes_on_and_say_a_busy_pane_by_its_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = opened(cx, true);
    set(cx, &view, TWO, agent(crate::wire::AgentState::Working, None));
    // The eye lists the tab for its agent, and the switch for each process is off: the row is the row it was, two lines, with no line of a pane under it.
    assert!(names(cx, handle, "side-each").is_empty());
    on_row(cx, handle, 0);
    click(cx, handle, "side-unfurl-", "side-unfurl-0");
    let rows = cx.update(|cx| view.read(cx).sidebar_rows(cx));
    let lines = model::each_of(&rows[0]);
    assert_eq!(lines.iter().map(|line| line.pane).collect::<Vec<_>>(), [ONE, TWO, THREE], "every pane has its line, in the order of the layout");
    assert_eq!(lines[1].words, "Working", "the pane with an agent says what it does");
    assert_eq!(lines[1].status, Some(mark::Status::Working));
    assert_eq!((lines[0].status, lines[2].status), (None, None), "a pane at rest has no mark of how it stands");
}

#[gpui_kit::test]
fn a_press_on_a_line_picks_its_pane_and_the_x_of_a_line_closes_that_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = opened(cx, false);
    on_row(cx, handle, 0);
    click(cx, handle, "side-unfurl-", "side-unfurl-0");
    // Mended to the new fact (b3336): a group of lines opens over a short time, so a line is pressed after it has.
    settle(cx, handle);
    click(cx, handle, "side-each-", "side-each-0-1");
    settle(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).tabs[0].focused), TWO, "the press picked the pane of its line, not the first pane");
    assert_eq!(names(cx, handle, "side-well-close-"), ["side-well-close-0-1"], "the pointer stays on the line that was pressed, which has its x");
    // The pointer goes away, and what its rest on the line opened (the card of the tab) goes with it.
    point_at(cx, handle, 900.0, 600.0);
    settle(cx, handle);
    assert_eq!(names(cx, handle, "side-well-close-"), Vec::<String>::new(), "no line has an x while the pointer is not on it");
    let (x, y) = middle_of(cx, handle, "side-each-0-2");
    point_at(cx, handle, x, y);
    assert_eq!(names(cx, handle, "side-well-close-"), ["side-well-close-0-2"], "the line that the pointer is on has its x, and no other");
    let (x, y) = middle_of(cx, handle, "side-well-close-0-2");
    point_at(cx, handle, x, y);
    click_at(cx, handle, x, y);
    settle(cx, handle);
    let (left, keyboard) = cx.update(|cx| {
        let ws = view.read(cx);
        (ws.float.panes(&ws.tabs[0]), ws.tabs[0].focused)
    });
    assert_eq!(left, [ONE, TWO], "the x closed the pane of its line and no other (the keyboard is in pane {keyboard})");
    assert_eq!(names(cx, handle, "side-each-0-").len(), 2, "and the well has the two that are left");
}

#[gpui_kit::test]
fn a_well_with_one_pane_left_is_put_away_with_no_line_and_no_chevron(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = opened(cx, false);
    on_row(cx, handle, 0);
    click(cx, handle, "side-unfurl-", "side-unfurl-0");
    for pane in [THREE, TWO] {
        cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.request_close_pane(pane, false, window, cx))).expect("the window is open");
        settle(cx, handle);
    }
    assert!(names(cx, handle, "side-each").is_empty(), "a tab of one pane has no lines");
    on_row(cx, handle, 0);
    assert_eq!(names(cx, handle, "side-unfurl-"), Vec::<String>::new(), "and nothing to unfurl, with the pointer on its row");
}
