//! The rows of the vertical list glide between their forms, in a window of GPUI's test platform (`sidebar/morph.rs` has the numbers, `row_morph.rs` what the list keeps): a row that gains the second
//! line of the eye (the panes of its tab stop but one) opens over a short time and not at once, the rows under it slide with it by the same distance in every frame, a row that gains the
//! lines of its busy panes opens room for them and one that loses them closes it, a change that is turned half way goes on from where the row is, and what nobody saw change does not glide:
//! a tab that was just opened, a list that came back from the strip, a window that is asked for no motion, and the press of the funnel, whose own move is the fade of the whole list
//! (`list_motion::SWAP`). No height of the window is pinned: each is read from the window itself, at rest, and the frames on the way are told by it.
//!
//! A probe writes where a box stands in whole points, so a place is read to within a point and a half.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const A: PaneId = 8970;
const B: PaneId = 8971;
const C: PaneId = 8972;
const D: PaneId = 8973;
const E: PaneId = 8974;

/// How far a place that a probe read may be from the one worked out, in points.
const WITHIN: f32 = 1.5;

/// The window lock of a test of this file with the clock pinned: the glide is counted on `widgets::now()`, which moves only by `pass` and `settle`, so how fast the machine is changes nothing. The
/// flag for motion is the process's: a test that turns it holds the lock, and the lock puts it back when the test ends, well or not, before it lets the window go.
struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// A window of 1000 x 700 with the vertical list, one tab for each of `tabs` (the first in front), the eye as asked and the switch for the lines of busy panes on, with motion wanted.
fn open(cx: &mut TestAppContext, eye: bool, tabs: &[&[PaneId]]) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|panes| panes.to_vec()).collect();
    let (lock, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, panes) in tabs.iter().enumerate() {
            tab_of(&mut ws, panes, &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws.config.activity_each_process = true;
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
    let scene = (Held { _lock: lock, _clock: clock }, handle, view);
    assert!(motion(cx, true), "the process says that motion is wanted");
    scene
}

/// What the system says about motion, as the window is told it, and what the widgets then say (`widgets::moves()`). It asks again for as long as another window's test turns it back.
fn motion(cx: &mut TestAppContext, wanted: bool) -> bool {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(1));
    loop {
        cx.update(|cx| {
            cx.set_reduce_motion(!wanted);
            crate::widgets::follow_the_system(cx);
        });
        if crate::widgets::moves() == wanted {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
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

/// The window drawn once.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Time passes (`ms` of the executor's clock and of the widgets') and the window is drawn once, as a person's screen is while they wait.
fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    let time = Duration::from_millis(ms);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    draw(cx, handle);
}

/// A long time passes: everything that glides has come to its end.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    pass(cx, handle, 600);
    pass(cx, handle, 600);
}

/// The boxes of the list's rows and of what stands in them, as the frame drew them.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "side-")
}

/// How tall the box `name` is, none where it is not drawn.
fn tall(seen: &BTreeMap<String, [f32; 4]>, name: &str) -> Option<f32> {
    seen.get(name).map(|at| at[3])
}

/// How tall the row `ix` is, and how tall the lines of its busy panes under it are (none is 0): what the frame drew.
fn heights(seen: &BTreeMap<String, [f32; 4]>, ix: usize) -> (f32, f32) {
    let row = tall(seen, &format!("side-tab-{ix}")).unwrap_or_else(|| panic!("row {ix} is not drawn; seen: {:?}", seen.keys().collect::<Vec<_>>()));
    (row, tall(seen, &format!("side-each-{ix}")).unwrap_or(0.0))
}

/// Where the row `ix` begins, from the top of the window.
fn top(seen: &BTreeMap<String, [f32; 4]>, ix: usize) -> f32 {
    seen.get(&format!("side-tab-{ix}")).unwrap_or_else(|| panic!("row {ix} is not drawn"))[1]
}

/// How far the row after the first begins from where the first begins, less what the first is tall and what its lines are: the gap between rows, which nothing in a glide changes.
fn gap(seen: &BTreeMap<String, [f32; 4]>, first: usize, next: usize) -> f32 {
    let (row, each) = heights(seen, first);
    top(seen, next) - top(seen, first) - row - each
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= WITHIN
}

/// Two gaps between rows are the same: each is made of four places that a probe rounded one by one, so they may differ by two points and a hair, and a row that jumps differs by its whole height.
fn same_gap(a: f32, b: f32) -> bool {
    (a - b).abs() <= 2.1
}

/// The funnel is pressed: the list is turned to the other view.
fn eye(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_activity(cx)));
}

/// The list is put into the strip and, a good while and a few frames later, back: the list has gone from the window altogether (it slides out over a short time, and a row that
/// is still drawn then is still on its way), so what it kept of its rows is no longer what the rows were when it was last drawn.
fn away_and_back(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, meanwhile: impl FnOnce(&mut TestAppContext)) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.tabs = crate::config::TabsLayout::Horizontal;
            cx.notify();
        })
    });
    settle(cx, handle);
    meanwhile(cx);
    pass(cx, handle, 50);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.tabs = crate::config::TabsLayout::Vertical;
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn a_row_that_gains_the_second_line_of_the_eye_opens_over_time_and_the_rows_under_it_slide_with_it(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, true, &[&[A, B], &[C], &[D]]);
    work(cx, &workspace, &[A, B, C, D]);
    settle(cx, handle);
    let rest = boxes(cx, handle);
    let (one, group) = heights(&rest, 0);
    assert!(group > 20.0, "two busy panes in the tab: the name is on one line and the group stands under it: row {one}, group {group}");
    let space = gap(&rest, 0, 1);

    // One of the two stops: the group goes and the row has the second line of the eye in its place.
    set(cx, &workspace, B, None);
    let first = boxes(cx, handle);
    assert!(near(heights(&first, 0).0, one), "the frame that finds the pane stopped draws the row as tall as it was: {} against {one}", heights(&first, 0).0);
    assert!(near(top(&first, 2), top(&rest, 2)), "and nothing under it has moved");

    let mut seen = vec![(0_u64, heights(&first, 0).0)];
    let mut at = 0_u64;
    for _ in 0..10 {
        pass(cx, handle, 40);
        at += 40;
        let now = boxes(cx, handle);
        seen.push((at, heights(&now, 0).0));
        assert!(same_gap(gap(&now, 0, 1), space), "{at} ms: the row under it stands one gap from its end: {} against {space}", gap(&now, 0, 1));
        assert!(same_gap(gap(&now, 1, 2), space), "{at} ms: and so does the one under that");
    }
    settle(cx, handle);
    let end = boxes(cx, handle);
    let (two, none) = heights(&end, 0);
    assert!(two > one + 4.0, "with the second line of the eye the row is taller than it was: {two} against {one}");
    assert_eq!(none, 0.0, "and no group is left under it");
    assert!(same_gap(gap(&end, 0, 1), space));
    for (ms, row) in &seen {
        assert!(*row >= one - WITHIN && *row <= two + WITHIN, "{ms} ms: {row} is outside the two heights {one} and {two}");
    }
    let (_, mid) = seen[2];
    assert!(mid > one + 1.0 && mid < two - 1.0, "80 ms into the glide the row is between its two heights: {mid} between {one} and {two}");
    assert!(seen.windows(2).all(|pair| pair[1].1 >= pair[0].1 - WITHIN), "the row only opens: {seen:?}");
    assert!(near(seen.last().map_or(0.0, |last| last.1), two), "and it has got there by 400 ms: {seen:?}");
}

#[gpui_kit::test]
fn the_row_that_has_opened_is_the_row_that_was_drawn_at_rest_in_that_form(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, true, &[&[A, B], &[C]]);
    work(cx, &workspace, &[A, B, C]);
    settle(cx, handle);
    set(cx, &workspace, B, None);
    pass(cx, handle, 40);
    settle(cx, handle);
    let glided = boxes(cx, handle);
    assert!(glided.contains_key("side-second-0"), "the row has the second line of the eye: {:?}", glided.keys().collect::<Vec<_>>());
    // The list that is away a moment has nothing of its rows to glide from: what it draws now is the form at rest, as a window that was just opened draws it.
    away_and_back(cx, handle, &workspace, |_| {});
    let fresh = boxes(cx, handle);
    // How long an agent has been as it is runs on its own clock, and its text may be a character wider by the time the list is back; and the list that has just come back is still
    // sliding in from the side. Neither is what the glide moves: the glide is in how high the boxes are and where they stand from the top.
    let steady = |seen: BTreeMap<String, [f32; 4]>| {
        seen.into_iter().filter(|(name, _)| !name.starts_with("side-age-")).map(|(name, at)| (name, [at[1], at[3]])).collect::<BTreeMap<_, _>>()
    };
    assert_eq!(steady(glided), steady(fresh), "at the end of the glide every box of the rows stands where the form at rest has it: nothing pops when the glide ends");
}

#[gpui_kit::test]
fn a_change_turned_half_way_goes_on_from_where_the_row_is(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, true, &[&[A, B], &[C]]);
    work(cx, &workspace, &[A, B, C]);
    settle(cx, handle);
    let (one, _) = heights(&boxes(cx, handle), 0);
    set(cx, &workspace, B, None);
    draw(cx, handle);
    pass(cx, handle, 60);
    let (half, _) = heights(&boxes(cx, handle), 0);
    assert!(half > one + 1.0, "the row is opening: {half} from {one}");

    work(cx, &workspace, &[B]);
    let turned = boxes(cx, handle);
    assert!(near(heights(&turned, 0).0, half), "the frame that finds the pane at work again draws the row where it was, not at an end: {} against {half}", heights(&turned, 0).0);
    let mut seen = Vec::new();
    for _ in 0..12 {
        pass(cx, handle, 40);
        seen.push(heights(&boxes(cx, handle), 0).0);
    }
    assert!(seen.iter().all(|row| *row >= one - WITHIN && *row <= half + 6.0), "the row closes without swinging past where it began: {seen:?} from {one} and {half}");
    settle(cx, handle);
    assert!(near(heights(&boxes(cx, handle), 0).0, one), "and it ends as tall as it began");
}

#[gpui_kit::test]
fn a_tab_with_a_second_busy_pane_opens_room_for_the_lines_of_its_panes_and_the_rows_after_it_slide(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, true, &[&[A, B], &[C]]);
    work(cx, &workspace, &[A, C]);
    settle(cx, handle);
    let rest = boxes(cx, handle);
    let (two_lines, none) = heights(&rest, 0);
    assert_eq!(none, 0.0, "one busy pane in the tab is the row it always was, with no group under it");
    let space = gap(&rest, 0, 1);

    work(cx, &workspace, &[B]);
    let first = boxes(cx, handle);
    let (row, group) = heights(&first, 0);
    assert!(near(row, two_lines) && group < WITHIN, "the frame that finds the second pane at work draws what it drew before: row {row}, group {group}");

    let mut samples = vec![(0_u64, row, group)];
    let mut at = 0_u64;
    for _ in 0..12 {
        pass(cx, handle, 40);
        at += 40;
        let now = boxes(cx, handle);
        let (row, group) = heights(&now, 0);
        samples.push((at, row, group));
        assert!(same_gap(gap(&now, 0, 1), space), "{at} ms: the tab under it stands one gap from the end of the group: {}", gap(&now, 0, 1));
    }
    settle(cx, handle);
    let end = boxes(cx, handle);
    let (one_line, whole) = heights(&end, 0);
    assert!(whole > 20.0 && one_line < two_lines - 4.0, "the name is on one line and the group stands under it: row {one_line}, group {whole}");
    assert!(same_gap(gap(&end, 0, 1), space));
    let (_, mid_row, mid_group) = samples[3];
    assert!(mid_group > 1.0 && mid_group < whole - 1.0, "120 ms in the group has opened part of the way: {mid_group} of {whole}");
    assert!(mid_row < two_lines - 1.0 && mid_row > one_line + 1.0, "and the row has closed part of the way: {mid_row} between {one_line} and {two_lines}");
    assert!(samples.windows(2).all(|pair| pair[1].2 >= pair[0].2 - WITHIN), "the group only opens: {samples:?}");

    // The panes stop one by one: the group closes and the row opens again, and the tab under it follows every frame.
    set(cx, &workspace, B, None);
    let mut at = 0_u64;
    for _ in 0..12 {
        pass(cx, handle, 40);
        at += 40;
        let now = boxes(cx, handle);
        assert!(same_gap(gap(&now, 0, 1), space), "{at} ms after a pane stops: the tab under it stands one gap from the end of the group");
    }
    settle(cx, handle);
    let back = boxes(cx, handle);
    assert_eq!(heights(&back, 0), (two_lines, 0.0), "with one busy pane left the row is what it was and no group is left");
}

#[gpui_kit::test]
fn a_tab_that_is_new_to_the_list_is_drawn_whole_and_does_not_glide(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, true, &[&[A], &[B]]);
    work(cx, &workspace, &[A, B]);
    settle(cx, handle);
    let (known, _) = heights(&boxes(cx, handle), 0);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| tab_of(ws, &[C], "tab 2", window, cx));
    })
    .expect("the window is open");
    work(cx, &workspace, &[C]);
    let seen = boxes(cx, handle);
    assert!(near(heights(&seen, 2).0, known), "a tab that has just come is as tall as the others in its first frame: {} against {known}", heights(&seen, 2).0);
}

#[gpui_kit::test]
fn a_list_that_was_in_the_strip_when_a_pane_stopped_comes_back_in_the_form_it_has_and_does_not_glide(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, true, &[&[A, B], &[C]]);
    work(cx, &workspace, &[A, B, C]);
    settle(cx, handle);
    let (one, _) = heights(&boxes(cx, handle), 0);
    away_and_back(cx, handle, &workspace, |cx| set(cx, &workspace, B, None));
    let back = boxes(cx, handle);
    settle(cx, handle);
    let (two, _) = heights(&boxes(cx, handle), 0);
    assert!(two > one + 4.0, "the second line of the eye makes the row taller: {two} against {one}");
    assert!(near(heights(&back, 0).0, two), "the list that comes back has the row as tall as it is, in its first frame: {} against {two}", heights(&back, 0).0);
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_row_is_in_its_new_form_in_the_first_frame(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, true, &[&[A, B], &[C]]);
    work(cx, &workspace, &[A, B, C]);
    settle(cx, handle);
    let (one, _) = heights(&boxes(cx, handle), 0);
    assert!(motion(cx, false), "the process says that motion is not wanted");
    set(cx, &workspace, B, None);
    let first = boxes(cx, handle);
    let (row, _) = heights(&first, 0);
    assert!(row > one + 4.0, "the row has the second line of the eye at once: {row} against {one}");
    settle(cx, handle);
    assert!(near(heights(&boxes(cx, handle), 0).0, row), "and it stays there");
}

#[gpui_kit::test]
fn a_row_at_rest_asks_for_no_frame_and_one_on_its_way_does(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, true, &[&[A, B], &[C]]);
    work(cx, &workspace, &[A, B, C]);
    settle(cx, handle);
    assert!(!cx.update(|cx| workspace.read(cx).sidebar.morph.wants_frame()), "a list at rest draws no frame of its own");
    let tab = cx.update(|cx| workspace.read(cx).tabs[0].id);
    let parts = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).sidebar.morph.parts_of(tab, crate::widgets::now()));
    set(cx, &workspace, B, None);
    pass(cx, handle, 40);
    let on_its_way = parts(cx);
    assert!(on_its_way.is_some_and(|parts| parts.moving), "40 ms into the glide the row is on its way: {on_its_way:?}");
    settle(cx, handle);
    let at_rest = parts(cx);
    assert!(at_rest.is_some_and(|parts| !parts.moving), "and at the end it is not: {at_rest:?}");
}

#[gpui_kit::test]
fn the_press_of_the_funnel_glides_no_row_and_the_rows_of_the_other_view_stand_where_they_end_in_the_first_frame(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, false, &[&[A], &[B], &[C]]);
    work(cx, &workspace, &[A, B, C]);
    settle(cx, handle);
    let (one, _) = heights(&boxes(cx, handle), 0);
    let tab = cx.update(|cx| workspace.read(cx).tabs[0].id);
    eye(cx, &workspace);
    let first = boxes(cx, handle);
    assert!(
        !cx.update(|cx| workspace.read(cx).sidebar.morph.parts_of(tab, crate::widgets::now())).is_some_and(|parts| parts.moving),
        "the press fades the list in, and no row of it is on its way"
    );
    settle(cx, handle);
    let end = boxes(cx, handle);
    assert!(heights(&end, 0).0 > one + 4.0, "with the eye on the rows are taller: {} against {one}", heights(&end, 0).0);
    for ix in 0..3 {
        assert!(
            near(heights(&first, ix).0, heights(&end, ix).0) && near(top(&first, ix), top(&end, ix)),
            "row {ix} stands where it ends from the first frame: {:?} at {} then {:?} at {}",
            heights(&first, ix), top(&first, ix), heights(&end, ix), top(&end, ix)
        );
    }
}

#[gpui_kit::test]
fn the_lines_of_panes_that_stop_are_drawn_while_they_fade_and_not_after(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open(cx, true, &[&[D, E]]);
    work(cx, &workspace, &[D, E]);
    settle(cx, handle);
    let rest = boxes(cx, handle);
    assert!(rest.contains_key("side-each-0-0") && rest.contains_key("side-each-0-1"), "two busy panes have a line each: {:?}", rest.keys().collect::<Vec<_>>());
    set(cx, &workspace, E, None);
    pass(cx, handle, 40);
    let going = boxes(cx, handle);
    assert!(going.contains_key("side-each-0-1"), "a line that is going is still drawn, as it was: {:?}", going.keys().collect::<Vec<_>>());
    settle(cx, handle);
    let gone = boxes(cx, handle);
    assert!(!gone.keys().any(|name| name.starts_with("side-each-")), "and when it has gone nothing of the group is left: {:?}", gone.keys().collect::<Vec<_>>());
}
