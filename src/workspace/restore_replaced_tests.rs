//! A window that comes back to the server it left, over a layout that names a pane that another pane took the place of since (a Thread where a shell stood, a restart): the pane
//! that is there now stands in the place of the old one, and is no stray at the end of the row (`PaneInfo::replaced`, `config::mend::replaced_by`). The window went before it
//! wrote the layout again, so the layout still names the old pane, which the server has ended. Windows are stand-ins and nothing is spawned.

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::config::{AxisState, NodeState, mend};
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

const SERVER: u64 = 4_242_000_011;

/// The window, its guard and the handle of it.
type Scene = (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>);

fn saved(pane: u32, name: &str) -> TabState {
    TabState {
        root: NodeState::Leaf { pane, cwd: None },
        focused: pane,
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

/// A tab of two panes side by side, the one with the keyboard on the left.
fn split(left: u32, right: u32, name: &str) -> TabState {
    let leaf = |pane| Box::new(NodeState::Leaf { pane, cwd: None });
    TabState { root: NodeState::Split { axis: AxisState::Columns, ratio: 0.5, first: leaf(left), second: leaf(right) }, ..saved(left, name) }
}

fn running(pane: u32, replaced: &[u32]) -> PaneInfo {
    PaneInfo { pid: 100 + pane, replaced: replaced.to_vec(), ..pane_info_for_test(pane) }
}

/// A window that restores `state` over the server that runs `live`, as a window does when it starts.
fn comes_back(cx: &mut TestAppContext, tabs: Vec<TabState>, live: Vec<PaneInfo>) -> Scene {
    comes_back_in_front(cx, tabs, live, 0)
}

/// `comes_back`, where the tab that stood in front when the window went away was the `front`th of the layout.
fn comes_back_in_front(cx: &mut TestAppContext, tabs: Vec<TabState>, live: Vec<PaneInfo>, front: usize) -> Scene {
    let state = State { server_id: SERVER, active: front, tabs, ..State::default() };
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.session = Session::from_panes_for_test(SERVER, live);
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    })
}

/// The pane in front of each tab, with the name of the tab.
fn row(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<(PaneId, Option<String>)> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| (tab.root.leaves()[0], tab.name.clone())).collect())
}

/// The panes of the first tab, from the left.
fn first_tab(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| view.read(cx).tabs[0].root.leaves())
}

/// How many panes of the window carry the line that says a layout was mended.
fn told(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).panes.values().filter(|pane| pane.note.as_ref().is_some_and(|note| note.text == mend::LINE)).count())
}

#[gpui_kit::test]
fn the_tab_that_was_in_front_is_in_front_again_when_a_tab_before_it_is_gone(cx: &mut TestAppContext) {
    // The layout names 10, 11 and 12 and the second tab was in front. The server has ended 10 while the window was away, so the first tab is left out and the second is the first of the row.
    let tabs = vec![saved(10, "one"), saved(11, "two"), saved(12, "three")];
    let live = vec![running(11, &[]), running(12, &[])];
    let (_guard, _handle, view) = comes_back_in_front(cx, tabs, live, 1);
    assert_eq!(row(cx, &view), [(11, Some("two".to_string())), (12, Some("three".to_string()))]);
    let front = cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].name.clone()
    });
    assert_eq!(front.as_deref(), Some("two"), "the tab that was in front is in front, and not the one that took its place in the row");
}

#[gpui_kit::test]
fn a_pane_that_took_the_place_of_a_named_one_comes_back_in_that_place_and_not_at_the_end_of_the_row(cx: &mut TestAppContext) {
    // The layout names 10, 11 and 12. The shell 11 was replaced by the Thread 13 and the window went before it wrote the layout again.
    let tabs = vec![saved(10, "one"), saved(11, "two"), saved(12, "three")];
    let live = vec![running(10, &[]), running(13, &[11]), running(12, &[])];
    let (_guard, _handle, view) = comes_back(cx, tabs, live);
    assert_eq!(
        row(cx, &view),
        [(10, Some("one".to_string())), (13, Some("two".to_string())), (12, Some("three".to_string()))],
        "the Thread stands where the shell stood, with the tab it was in"
    );
    assert_eq!(cx.update(|cx| view.read(cx).panes.len()), 3, "no pane is made twice and none is left over as a stray");
}

#[gpui_kit::test]
fn a_pane_that_replaced_a_chain_of_panes_comes_back_in_the_place_of_the_one_that_the_layout_names(cx: &mut TestAppContext) {
    // 11 was replaced by 13 and 13 by 15, and the layout was written when 11 stood there.
    let tabs = vec![saved(10, "one"), saved(11, "two")];
    let live = vec![running(10, &[]), running(15, &[11, 13])];
    let (_guard, _handle, view) = comes_back(cx, tabs, live);
    assert_eq!(row(cx, &view), [(10, Some("one".to_string())), (15, Some("two".to_string()))]);
}

#[gpui_kit::test]
fn a_pane_that_says_nothing_of_a_place_it_took_is_a_stray_at_the_end_of_the_row_as_it_was(cx: &mut TestAppContext) {
    // A server from before the word: the layout's 11 is a pane that is gone, and the pane that stands in its place has no tab.
    let tabs = vec![saved(10, "one"), saved(11, "two"), saved(12, "three")];
    let live = vec![running(10, &[]), running(13, &[]), running(12, &[])];
    let (_guard, _handle, view) = comes_back(cx, tabs, live);
    let panes: Vec<PaneId> = row(cx, &view).into_iter().map(|(pane, _)| pane).collect();
    assert_eq!(panes, [10, 12, 13], "the old way: the missing pane is left out, and the new one is a tab of its own at the end");
}

#[gpui_kit::test]
fn a_split_that_names_a_replaced_pane_keeps_both_its_sides_and_is_not_said_to_be_mended(cx: &mut TestAppContext) {
    let tabs = vec![split(11, 12, "two")];
    let live = vec![running(13, &[11]), running(12, &[])];
    let (_guard, _handle, view) = comes_back(cx, tabs, live);
    assert_eq!(first_tab(cx, &view), [13, 12], "the Thread is on the side where the shell stood");
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 1, "and is no tab of its own at the end");
    assert_eq!(told(cx, &view), 0, "no pane of the layout was missing, so nothing is said of a mended layout");
}

#[gpui_kit::test]
fn a_split_that_names_a_pane_that_nothing_took_the_place_of_loses_that_side_and_is_said_to_be_mended(cx: &mut TestAppContext) {
    // A server from before the word: the side that the layout names is gone, and the new pane has no place in the layout.
    let tabs = vec![split(11, 12, "two")];
    let live = vec![running(13, &[]), running(12, &[])];
    let (_guard, _handle, view) = comes_back(cx, tabs, live);
    assert_eq!(first_tab(cx, &view), [12], "the old way: the side that is gone is left out");
    assert_eq!(told(cx, &view), 1, "and the layout is said to have been mended");
}

#[gpui_kit::test]
fn a_pane_that_the_layout_names_stays_in_its_own_place_whatever_it_replaced(cx: &mut TestAppContext) {
    // The layout names both 11 and 13 (a window that saved it after the change, but not the old pane's place): 13 keeps the place that it is named in.
    let tabs = vec![saved(10, "one"), saved(11, "two"), saved(13, "three")];
    let live = vec![running(10, &[]), running(13, &[11])];
    let (_guard, _handle, view) = comes_back(cx, tabs, live);
    assert_eq!(row(cx, &view), [(10, Some("one".to_string())), (13, Some("three".to_string()))], "13 is in its own tab, and 11 is the pane that is gone");
}
