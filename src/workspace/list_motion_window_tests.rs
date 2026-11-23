//! The motion of the rows of the list (`b3341`): a press on a project's heading folds its quiet tabs away, and the rows under them come up as the tabs go, and a second press
//! unfolds them the same way; a press on the funnel turns the list to the other view and the rows come in as the list is drawn, where they used to be changed at once. A window of
//! GPUI's test platform with stand-in panes, the clock of its motion stepped by hand and counted in the time of a move (`list_motion::FOLD`, `list_motion::SWAP`).

use super::list_motion::{FOLD, SWAP};
use super::popover_kit::{click, spots};
use super::tab_list_rows_tests::{agent, open, set, Opened};
use super::*;
use crate::wire::AgentState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test gives a pane.
const FRONT: PaneId = 9671;
const AT_WORK: PaneId = 9672;
const ASKS: PaneId = 9673;
const BETA_ONE: PaneId = 9674;
const BETA_TWO: PaneId = 9675;
const LOOSE: PaneId = 9676;

const ALPHA: &str = "/work/alpha";
const BETA: &str = "/work/beta";

/// Six tabs: three of the project `alpha` (the first in front, the second at work, the third asking), two of `beta` and one that is in no project.
fn six(cx: &mut TestAppContext) -> Opened {
    let opened = open(cx, &[(FRONT, "front"), (AT_WORK, "works"), (ASKS, "asks"), (BETA_ONE, "beta one"), (BETA_TWO, "beta two"), (LOOSE, "loose")], false);
    let view = opened.2.clone();
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            for (ix, root) in [Some(ALPHA), Some(ALPHA), Some(ALPHA), Some(BETA), Some(BETA), None].into_iter().enumerate() {
                ws.tabs[ix].kept_with = root.map(PathBuf::from);
            }
            cx.notify();
        })
    });
    set(cx, &view, AT_WORK, agent(AgentState::Working, Some("Reading src/lib.rs")));
    set(cx, &view, ASKS, agent(AgentState::Waiting, Some("Run `ls`?")));
    opened
}

/// Time goes by for the motion of the list, and a frame is drawn.
fn later(cx: &mut TestAppContext, handle: AnyWindowHandle, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A part of the time of a move goes by.
fn part(cx: &mut TestAppContext, handle: AnyWindowHandle, of: Duration, share: f32) {
    later(cx, handle, of.mul_f32(share));
}

/// Where a control of the list was drawn in a frame drawn now: its left and top edge, its width and height, how clear it is. The numbers are the ones that were laid out, not the
/// ones that `spots` rounds to whole points.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32, f32, f32, f32) {
    spots(cx, handle, "side-");
    let (x, y, w, h, clear, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn:\n{}", crate::probe::all()));
    (x, y, w, h, clear)
}

fn top_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> f32 {
    drawn(cx, handle, name).1
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

/// The places of the tabs that a frame draws a row for.
fn drawn_tabs(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<usize> {
    let mut places: Vec<usize> = spots(cx, handle, "side-tab-").into_keys().filter_map(|name| name.strip_prefix("side-tab-")?.parse().ok()).collect();
    places.sort_unstable();
    places
}

#[gpui_kit::test]
fn a_press_on_a_heading_folds_its_quiet_row_away_and_the_rows_under_it_come_up_as_it_goes(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    let start = top_of(cx, handle, "side-heading-1");
    let row = drawn(cx, handle, "side-tab-1").3;
    click(cx, handle, "side-heading-", "side-heading-0");
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5], "the press has been made and no time has gone by: the row is still there");
    assert!(near(top_of(cx, handle, "side-heading-1"), start), "and nothing under it has moved yet");
    part(cx, handle, FOLD, 0.2);
    let early = top_of(cx, handle, "side-heading-1");
    assert!(early < start - 1.0 && early > start - row + 1.0, "a fifth of the time on, the row is part gone and the heading under it part of the way up: {start} {early} (the row is {row})");
    part(cx, handle, FOLD, 0.3);
    let middle = top_of(cx, handle, "side-heading-1");
    assert!(middle <= early && middle > start - row - 0.1, "and it goes on up and never back: {early} then {middle}");
    part(cx, handle, FOLD, 1.0);
    assert!(near(top_of(cx, handle, "side-heading-1"), start - row), "when the time is out the heading is a whole row up: {start} {row}");
    assert_eq!(drawn_tabs(cx, handle), [0, 2, 3, 4, 5], "and the row that was put away is no longer built");
}

#[gpui_kit::test]
fn a_second_press_lets_the_row_grow_back_and_a_press_in_the_middle_turns_the_motion_round_from_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    let start = top_of(cx, handle, "side-heading-1");
    let row = drawn(cx, handle, "side-tab-1").3;
    click(cx, handle, "side-heading-", "side-heading-0");
    part(cx, handle, FOLD, 2.0);
    assert!(near(top_of(cx, handle, "side-heading-1"), start - row), "folded");
    click(cx, handle, "side-heading-", "side-heading-0");
    assert!(near(top_of(cx, handle, "side-heading-1"), start - row), "the second press has been made and no time has gone by: nothing has moved yet");
    part(cx, handle, FOLD, 0.2);
    let early = top_of(cx, handle, "side-heading-1");
    assert!(early > start - row + 1.0 && early < start - 1.0, "a fifth of the time on the row is part of the way back: {early}");
    // Turned round on the way: the heading goes up again from where it is, and does not jump.
    click(cx, handle, "side-heading-", "side-heading-0");
    let turned = top_of(cx, handle, "side-heading-1");
    assert!(near(turned, early), "a press in the middle takes the motion from where it is: {early} then {turned}");
    part(cx, handle, FOLD, 2.0);
    assert!(near(top_of(cx, handle, "side-heading-1"), start - row), "and it ends folded");
    click(cx, handle, "side-heading-", "side-heading-0");
    part(cx, handle, FOLD, 2.0);
    assert!(near(top_of(cx, handle, "side-heading-1"), start), "pressed once more it ends where it began");
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5]);
}

#[gpui_kit::test]
fn the_tab_that_asks_and_the_tab_in_front_stay_whole_while_a_project_folds(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    let (front, asks) = (drawn(cx, handle, "side-tab-0"), drawn(cx, handle, "side-tab-2"));
    click(cx, handle, "side-heading-", "side-heading-0");
    part(cx, handle, FOLD, 0.2);
    let (now_front, now_asks) = (drawn(cx, handle, "side-tab-0"), drawn(cx, handle, "side-tab-2"));
    assert!(near(now_front.1, front.1) && near(now_front.3, front.3), "the tab in front is where it was and as tall: {front:?} {now_front:?}");
    assert!(near(now_asks.3, asks.3), "the tab that asks is as tall as it was: {asks:?} {now_asks:?}");
    assert!(now_asks.1 < asks.1 - 1.0, "and stands higher, for the row between it and the tab in front is going: {asks:?} {now_asks:?}");
}

#[gpui_kit::test]
fn a_press_on_the_funnel_brings_the_other_view_in_and_the_rows_are_whole_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    assert!((drawn(cx, handle, "side-tab-2").4 - 1.0).abs() < 0.01, "a row is whole to begin with");
    click(cx, handle, "side-", "side-eye");
    assert!(drawn(cx, handle, "side-tab-2").4 < 0.2, "the press has been made and no time has gone by: the rows of the other view are all but clear");
    part(cx, handle, SWAP, 0.15);
    let early = drawn(cx, handle, "side-tab-2").4;
    assert!(early > 0.05 && early < 0.95, "a little of the time on the rows are part of the way in: {early}");
    part(cx, handle, SWAP, 0.25);
    assert!(drawn(cx, handle, "side-tab-2").4 >= early, "and they go on in");
    part(cx, handle, SWAP, 2.0);
    assert!((drawn(cx, handle, "side-tab-2").4 - 1.0).abs() < 0.01, "when the time is out they are whole");
    click(cx, handle, "side-", "side-eye");
    assert!(drawn(cx, handle, "side-tab-2").4 < 0.2, "and the press back turns the view in the same way");
    part(cx, handle, SWAP, 2.0);
    assert!((drawn(cx, handle, "side-tab-2").4 - 1.0).abs() < 0.01);
}

#[gpui_kit::test]
fn the_swap_moves_no_row_of_the_list_a_point_and_the_funnel_of_the_foot_is_not_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    click(cx, handle, "side-", "side-eye");
    let begun = ["side-tab-1", "side-tab-2", "side-eye"].map(|name| drawn(cx, handle, name));
    part(cx, handle, SWAP, 2.0);
    let ended = ["side-tab-1", "side-tab-2", "side-eye"].map(|name| drawn(cx, handle, name));
    for (at, name) in ["side-tab-1", "side-tab-2", "side-eye"].into_iter().enumerate() {
        assert!(near(begun[at].0, ended[at].0) && near(begun[at].1, ended[at].1) && near(begun[at].2, ended[at].2) && near(begun[at].3, ended[at].3), "{name} stands where it ends from the first frame: {:?} {:?}", begun[at], ended[at]);
    }
    assert!((begun[2].4 - 1.0).abs() < 0.01, "and the funnel is whole while the rows come in");
}
