//! A saved layout that names the same pane twice comes back in the window with the pane once, and the window says that it mended the layout, once (b490, item t5
//! of `build107_rex_p1a_panes_focus_and_fade`; `config::mend` has the rule and its unit tests). GPUI's test window and a closed session: nothing is spawned, and
//! the layout is read as the layout of a server that is gone, so that every pane it names is made again.

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::config::{AxisState, NodeState, mend};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use std::collections::BTreeMap;

fn leaf(pane: u32) -> NodeState {
    NodeState::Leaf { pane, cwd: None }
}

fn columns(first: NodeState, second: NodeState) -> NodeState {
    NodeState::Split { axis: AxisState::Columns, ratio: 0.5, first: Box::new(first), second: Box::new(second) }
}

fn saved(root: NodeState, focused: u32, name: &str) -> TabState {
    TabState {
        root,
        focused,
        name: Some(name.to_string()),
        kept_with: None,
        pinned: false,
        zoomed: None,
        marks: BTreeMap::new(),
        managers: Vec::new(),
        agents: BTreeMap::new(),
        floats: Vec::new(),
        panel: None,
    }
}

fn layout(tabs: Vec<TabState>) -> State {
    State { server_id: 999_999, active: 0, tabs, ..State::default() }
}

/// The window restores `state`, as it does when it comes up.
fn comes_back(cx: &mut TestAppContext, state: State) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    let made = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    cx.update_window(made.1, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    made
}

/// How many panes of the window carry the line that says a layout was mended.
fn told(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).panes.values().filter(|pane| pane.note.as_ref().is_some_and(|note| note.text == mend::LINE)).count())
}

fn leaves(cx: &mut TestAppContext, view: &Entity<Workspace>, tab: usize) -> Vec<PaneId> {
    cx.update(|cx| view.read(cx).tabs[tab].root.leaves())
}

#[gpui_kit::test]
fn a_pane_named_twice_comes_back_once_and_the_window_says_so_once(cx: &mut TestAppContext) {
    let state = layout(vec![saved(columns(leaf(3), leaf(3)), 3, "double"), saved(leaf(5), 5, "other")]);
    let (_guard, _handle, view) = comes_back(cx, state);
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 2, "both tabs come back");
    assert_eq!(leaves(cx, &view, 0).len(), 1, "the pane that was named twice is one pane");
    assert_eq!(leaves(cx, &view, 1).len(), 1);
    assert_eq!(told(cx, &view), 1, "one line, in one pane");
}

#[gpui_kit::test]
fn a_layout_that_agrees_with_itself_comes_back_whole_and_says_nothing(cx: &mut TestAppContext) {
    let state = layout(vec![saved(columns(leaf(1), columns(leaf(2), leaf(3))), 2, "three"), saved(leaf(4), 4, "one")]);
    let (_guard, _handle, view) = comes_back(cx, state);
    assert_eq!(leaves(cx, &view, 0).len(), 3);
    assert_eq!(leaves(cx, &view, 1).len(), 1);
    assert_eq!(told(cx, &view), 0, "nothing was wrong, so nothing is said");
}

#[gpui_kit::test]
fn a_pane_that_two_tabs_name_stays_in_the_first_and_every_other_pane_stays(cx: &mut TestAppContext) {
    let state = layout(vec![saved(columns(leaf(1), leaf(2)), 1, "first"), saved(columns(leaf(2), leaf(3)), 3, "second")]);
    let (_guard, _handle, view) = comes_back(cx, state);
    assert_eq!(leaves(cx, &view, 0).len(), 2);
    assert_eq!(leaves(cx, &view, 1).len(), 1, "the second tab keeps the pane that is its own");
    assert_eq!(cx.update(|cx| view.read(cx).panes.len()), 3, "three panes in all: none lost and none made twice");
    assert_eq!(told(cx, &view), 1);
}

#[gpui_kit::test]
fn a_tree_of_one_pane_named_four_times_is_that_pane_alone(cx: &mut TestAppContext) {
    let state = layout(vec![saved(columns(columns(leaf(7), leaf(7)), columns(leaf(7), leaf(7))), 7, "same")]);
    let (_guard, _handle, view) = comes_back(cx, state);
    assert_eq!(leaves(cx, &view, 0).len(), 1);
    assert_eq!(told(cx, &view), 1);
}

#[gpui_kit::test]
fn a_file_that_was_cut_short_says_so_once_even_when_what_was_read_agrees_with_itself(cx: &mut TestAppContext) {
    let mut state = layout(vec![saved(columns(leaf(1), leaf(2)), 1, "whole")]);
    state.mended = mend::FileMended(1);
    let (_guard, _handle, view) = comes_back(cx, state);
    assert_eq!(leaves(cx, &view, 0).len(), 2, "the tab that was whole is whole");
    assert_eq!(told(cx, &view), 1);
}

/// The notes of the window's panes that say the tabs of last time could not be read, as (text, fault, plain).
fn unread_notes(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<(String, bool, bool)> {
    cx.update(|cx| {
        let panes = &view.read(cx).panes;
        let notes = panes.values().filter_map(|pane| pane.note.as_ref());
        notes.filter(|note| note.text.starts_with("Cursio could not read your tabs")).map(|note| (note.text.clone(), note.bad, note.plain)).collect()
    })
}

#[gpui_kit::test]
fn tabs_that_could_not_be_read_are_said_once_with_the_cause_and_as_no_fault(cx: &mut TestAppContext) {
    let mut state = layout(vec![saved(leaf(1), 1, "first")]);
    state.unread = mend::FileUnread(Some("the file is damaged".to_string()));
    let (_guard, _handle, view) = comes_back(cx, state);
    let said = unread_notes(cx, &view);
    assert_eq!(said.len(), 1, "one line, in one pane: {said:?}");
    assert!(said[0].0.contains("the file is damaged"), "the cause is in the line: {}", said[0].0);
    assert!(!said[0].1 && said[0].2, "a calm line: no mark of a fault, and none of a success");
}

#[gpui_kit::test]
fn a_layout_that_was_read_says_nothing_of_a_file_that_could_not_be(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = comes_back(cx, layout(vec![saved(leaf(1), 1, "first")]));
    assert!(unread_notes(cx, &view).is_empty(), "nothing was wrong, so nothing is said");
}

#[gpui_kit::test]
fn a_window_that_does_not_keep_its_layout_reads_none_and_says_nothing(cx: &mut TestAppContext) {
    let made = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        ws.persist = false;
        let state = layout(vec![saved(columns(leaf(3), leaf(3)), 3, "double")]);
        ws.restore(&state, window, cx);
        ws
    });
    assert_eq!(told(cx, &made.2), 0);
}
