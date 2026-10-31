//! Moving tabs in the vertical list (`build96`, t5): a tab goes up or down a row with a key or from the palette, and a whole project is
//! dragged by its heading to another place in the list. The list is by project: its rows are the tabs kept with a project, one group after
//! the other in the order of each project's first tab. A tab moves only inside its own group (it cannot be put into another project by
//! moving it), a project moves as one, and a drag that ends where it began changes nothing. Real keys, a real palette and a real drag, in
//! windows of GPUI's test platform with stand-in panes (tab N, counting from 1, holds the pane numbered N).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit as kit;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext};
use std::time::Duration;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window with a tab for each of `projects` (the number of the project the tab is kept with), `front` in front, the tabs in the list at
/// the side or in the strip, with the app's keys.
fn open(cx: &mut TestAppContext, projects: &[usize], front: usize, vertical: bool) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let projects = projects.to_vec();
    let (guard, handle, view) = kit::window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for (ix, project) in projects.iter().enumerate() {
            tab_of(&mut ws, &[ix as u32 + 1], &format!("tab {ix}"), window, cx);
            ws.tabs[ix].kept_with = Some(PathBuf::from(format!("/tmp/move-project-{project}")));
        }
        ws.active = front;
        if vertical {
            ws.config.tabs = crate::config::TabsLayout::Vertical;
        }
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1100.0), gpui_kit::px(800.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view, clock)
}

/// The panes of the tabs in the order of `tabs`: what the window keeps (and writes) as the order of the strip.
fn row(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| tab.focused).collect())
}

/// The panes of the tabs in the order the list shows them, top to bottom.
fn listed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update_window(handle, |_, window, cx| {
        let ws = view.read(cx);
        ws.listed_tabs(window, cx).unwrap_or_default().into_iter().map(|ix| ws.tabs[ix].focused).collect()
    })
    .expect("the window is open")
}

/// The pane in front.
fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].focused
    })
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) {
    cx.simulate_keystrokes(handle, "cmd-shift-p");
    settle(cx, handle);
    let typed: Vec<String> = words.chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect();
    cx.simulate_keystrokes(handle, &typed.join(" "));
    settle(cx, handle);
    cx.simulate_keystrokes(handle, "enter");
    settle(cx, handle);
}

fn press_keys(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

// Projects 0, 1, 0, 1, 0: the list shows the tabs 1, 3 and 5 of project 0 (panes 1, 3, 5), then the tabs 2 and 4 of project 1.
const INTERLEAVED: [usize; 5] = [0, 1, 0, 1, 0];

#[gpui_kit::test]
fn move_tab_down_from_the_palette_moves_the_tab_a_row_down_inside_its_project(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &INTERLEAVED, 0, true);
    assert_eq!(listed(cx, handle, &view), vec![1, 3, 5, 2, 4]);
    run(cx, handle, "move tab down");
    assert_eq!(listed(cx, handle, &view), vec![3, 1, 5, 2, 4], "pane 1 is a row lower; the project below is as it was");
    assert_eq!(front(cx, &view), 1, "and it is still the tab in front");
}

#[gpui_kit::test]
fn move_tab_up_from_the_palette_moves_it_a_row_up_and_at_the_top_of_its_project_does_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &INTERLEAVED, 2, true);
    run(cx, handle, "move tab up");
    assert_eq!(listed(cx, handle, &view), vec![3, 1, 5, 2, 4], "pane 3 goes above pane 1");
    let before = row(cx, &view);
    press_keys(cx, handle, "ctrl-alt-up");
    assert_eq!(row(cx, &view), before, "at the top of its project a tab does not move into the project above, or anywhere");
    assert_eq!(front(cx, &view), 3);
}

#[gpui_kit::test]
fn the_keys_move_the_tab_in_front_in_the_list_and_stop_at_the_ends(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &INTERLEAVED, 0, true);
    press_keys(cx, handle, "ctrl-alt-down");
    assert_eq!(listed(cx, handle, &view), vec![3, 1, 5, 2, 4]);
    press_keys(cx, handle, "ctrl-alt-down");
    assert_eq!(listed(cx, handle, &view), vec![3, 5, 1, 2, 4]);
    press_keys(cx, handle, "ctrl-alt-down");
    assert_eq!(listed(cx, handle, &view), vec![3, 5, 1, 2, 4], "the last row of a project does not go down into the next one");
    press_keys(cx, handle, "ctrl-alt-up");
    assert_eq!(listed(cx, handle, &view), vec![3, 1, 5, 2, 4]);
}

#[gpui_kit::test]
fn in_the_strip_up_and_down_are_left_and_right(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0, 0, 0, 0], 1, false);
    press_keys(cx, handle, "ctrl-alt-down");
    assert_eq!(row(cx, &view), vec![1, 3, 2, 4], "a row of tabs has no up and down: down is right");
    press_keys(cx, handle, "ctrl-alt-up");
    press_keys(cx, handle, "ctrl-alt-up");
    assert_eq!(row(cx, &view), vec![2, 1, 3, 4]);
}

#[gpui_kit::test]
fn one_tab_alone_has_nowhere_to_go(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0], 0, true);
    press_keys(cx, handle, "ctrl-alt-down");
    press_keys(cx, handle, "ctrl-alt-up");
    run(cx, handle, "move tab down");
    assert_eq!(row(cx, &view), vec![1]);
}

#[gpui_kit::test]
fn the_palette_offers_a_move_only_where_there_is_somewhere_to_move_to(cx: &mut TestAppContext) {
    let (_guard, _handle, view, _clock) = open(cx, &INTERLEAVED, 0, true);
    let offered = |cx: &mut TestAppContext, word: &str| {
        cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.title.eq_ignore_ascii_case(word)))
    };
    assert!(offered(cx, "Move tab down"), "the first of its project can go down");
    assert!(!offered(cx, "Move tab up"), "and has no row above it to go to");
}

/// Where a heading of the list is drawn, top to bottom: its left and top edge, its width and its height.
fn headings(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<[f32; 4]> {
    let mut found: Vec<[f32; 4]> = kit::spots(cx, handle, "side-heading-").into_values().collect();
    found.sort_by(|a, b| a[1].total_cmp(&b[1]));
    found
}

/// The middle of the heading at `at` (counting from the top).
fn heading_middle(cx: &mut TestAppContext, handle: AnyWindowHandle, at: usize) -> gpui_kit::Point<gpui_kit::Pixels> {
    let spot = headings(cx, handle)[at];
    gpui_kit::point(gpui_kit::px(spot[0] + 24.0), gpui_kit::px(spot[1] + spot[3] * 0.5))
}

/// A drag from the heading `from` to the heading `to`, with the mouse held between.
fn drag_heading(cx: &mut TestAppContext, handle: AnyWindowHandle, from: usize, to: usize) {
    let (start, end) = (heading_middle(cx, handle, from), heading_middle(cx, handle, to));
    cx.update_window(handle, |_, window, cx| window.drag(start, end, cx)).expect("the window is open");
    settle(cx, handle);
}

#[gpui_kit::test]
fn a_whole_project_is_dragged_by_its_heading_to_another_place_in_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &INTERLEAVED, 0, true);
    assert_eq!(headings(cx, handle).len(), 2, "the list has a heading for each project");
    drag_heading(cx, handle, 1, 0);
    assert_eq!(listed(cx, handle, &view), vec![2, 4, 1, 3, 5], "the second project, whole, is above the first");
    assert_eq!(front(cx, &view), 1, "the tab in front is still the tab in front");
}

#[gpui_kit::test]
fn dragged_down_a_project_goes_under_the_one_it_is_let_go_on(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2, 0, 1, 2], 0, true);
    assert_eq!(listed(cx, handle, &view), vec![1, 4, 2, 5, 3, 6]);
    drag_heading(cx, handle, 0, 2);
    assert_eq!(listed(cx, handle, &view), vec![2, 5, 3, 6, 1, 4], "the first project is under the third: the tabs of each keep their order");
}

#[gpui_kit::test]
fn a_project_dragged_onto_its_own_heading_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &INTERLEAVED, 0, true);
    let before = row(cx, &view);
    drag_heading(cx, handle, 0, 0);
    assert_eq!(row(cx, &view), before, "the heading dropped on itself");
    drag_heading(cx, handle, 1, 1);
    assert_eq!(row(cx, &view), before);
}

#[gpui_kit::test]
fn the_drag_back_puts_the_projects_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2], 0, true);
    let before = row(cx, &view);
    drag_heading(cx, handle, 2, 0);
    assert_eq!(listed(cx, handle, &view), vec![3, 1, 2], "the third is at the top");
    // The drag back: the project that went is taken from where it stands and let go on the one that took its old place.
    drag_heading(cx, handle, 0, 2);
    assert_eq!(listed(cx, handle, &view), vec![1, 2, 3]);
    assert_eq!(row(cx, &view), before, "every tab is where it was, in the strip too");
}

#[gpui_kit::test]
fn the_heading_that_a_project_would_take_the_place_of_is_lit_while_it_is_carried_and_not_after(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &INTERLEAVED, 0, true);
    let (start, over) = (heading_middle(cx, handle, 1), heading_middle(cx, handle, 0));
    cx.update_window(handle, |_, window, cx| {
        let down = MouseDownEvent { button: MouseButton::Left, position: start, modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(down.to_platform_input(), cx);
        for step in 1..=6 {
            let at = gpui_kit::point(start.x, start.y + (over.y - start.y) * (step as f32 / 6.0));
            let moved = MouseMoveEvent { position: at, pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
            window.dispatch_event(moved.to_platform_input(), cx);
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
    assert_eq!(kit::drawn(cx, handle, "side-project-lit-"), vec!["side-project-lit-0".to_string()], "the heading under the pointer is lit");
    cx.update_window(handle, |_, window, cx| {
        let up = MouseUpEvent { button: MouseButton::Left, position: over, modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(up.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    assert!(kit::drawn(cx, handle, "side-project-lit-").is_empty(), "nothing is lit once it is let go");
    assert_eq!(listed(cx, handle, &view), vec![2, 4, 1, 3, 5]);
}

#[gpui_kit::test]
fn a_project_let_go_on_nothing_leaves_no_heading_lit(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &INTERLEAVED, 0, true);
    let before = row(cx, &view);
    let (start, over) = (heading_middle(cx, handle, 1), heading_middle(cx, handle, 0));
    let nowhere = gpui_kit::point(gpui_kit::px(700.0), gpui_kit::px(400.0));
    cx.update_window(handle, |_, window, cx| {
        let down = MouseDownEvent { button: MouseButton::Left, position: start, modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(down.to_platform_input(), cx);
        for at in [gpui_kit::point(start.x, start.y - gpui_kit::px(6.0)), over, nowhere] {
            let moved = MouseMoveEvent { position: at, pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
            window.dispatch_event(moved.to_platform_input(), cx);
            window.render_frame(cx);
        }
        let up = MouseUpEvent { button: MouseButton::Left, position: nowhere, modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(up.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    assert!(kit::drawn(cx, handle, "side-project-lit-").is_empty(), "the pointer left the heading: nothing is lit");
    assert_eq!(row(cx, &view), before, "and nothing moved");
}

/// The middle of the row of the tab at `ix`, `rel` down it (0 at its top, 1 at its bottom).
fn row_at(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize, rel: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    let spots = kit::spots(cx, handle, "side-tab-");
    let spot = *spots.get(&format!("side-tab-{ix}")).unwrap_or_else(|| panic!("row {ix} is not drawn; what is: {:?}", spots.keys().collect::<Vec<_>>()));
    gpui_kit::point(gpui_kit::px(spot[0] + spot[2] * 0.5), gpui_kit::px(spot[1] + spot[3] * rel))
}

#[gpui_kit::test]
fn a_tab_dropped_on_its_own_row_changes_nothing_and_the_drag_back_undoes_a_move(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[0, 0, 0, 0], 0, true);
    let before = row(cx, &view);
    let (start, own) = (row_at(cx, handle, 0, 0.5), row_at(cx, handle, 0, 0.9));
    cx.update_window(handle, |_, window, cx| window.drag(start, own, cx)).expect("the window is open");
    settle(cx, handle);
    assert_eq!(row(cx, &view), before, "a tab let go on the edge of its own row stays where it was");
    // Tab 1 goes under tab 3, in the lower edge of its row.
    let (start, under) = (row_at(cx, handle, 0, 0.5), row_at(cx, handle, 2, 0.92));
    cx.update_window(handle, |_, window, cx| window.drag(start, under, cx)).expect("the window is open");
    settle(cx, handle);
    assert_eq!(row(cx, &view), vec![2, 3, 1, 4], "it went under the third");
    // The drag back: from where it is to the upper edge of the row that is first.
    let (start, over) = (row_at(cx, handle, 2, 0.5), row_at(cx, handle, 0, 0.08));
    cx.update_window(handle, |_, window, cx| window.drag(start, over, cx)).expect("the window is open");
    settle(cx, handle);
    assert_eq!(row(cx, &view), before, "dragged back to the top, the order is as it was");
}
