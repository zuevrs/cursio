//! A tab that is muted (`build129`, t3, b676; Rex has `Mute Notifications` for one session): the line in the menu of a tab, the little crossed bell
//! that says it, the notices that stop while the dot stays, and the list that a restart keeps. Window tests: the press goes through the real input
//! path and the lines are read by the names that scripts know them by; what a pane says to the system is listened to as `away_status_tests` does.
//! The shell's half (the asks, and the number on the Dock icon) is in `shell/tab_mute_tests.rs`.

use super::away_status_tests::{FRONT, THREAD, Told, marked, prints, says, scene, up};
use super::door_tests::quiet_workspace;
use super::plus_door_tests::{right_press, top_of, two_tabs};
use super::popover_kit::{click, drawn, window};
use super::*;
use crate::chat::{Event, How};
use crate::config::{AxisState, NewTabOpens, NodeState, TabsLayout};
use crate::notify::Kind;
use crate::wire::AgentState;
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Mutes the tab that holds `pane`, or lets it speak again, as the line of its menu does.
fn mute(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, on: bool) {
    workspace.update(cx, |ws, cx| ws.mute_tab_of_pane_for_test(pane, on, cx));
}

/// The id of the tab at place `ix`, and whether the window holds it as muted.
fn muted_at(cx: &mut TestAppContext, workspace: &Entity<Workspace>, ix: usize) -> bool {
    workspace.read_with(cx, |ws, _| ws.tab_muted(ws.tabs[ix].id))
}

/// A line of the menu of a tab, as scripts name it.
fn has_line(lines: &[String], name: &str) -> bool {
    lines.iter().any(|line| line == name)
}

#[gpui_kit::test]
fn the_menu_of_a_tab_in_the_strip_has_mute_tab_after_pin_tab_and_the_line_mutes_it_and_a_bell_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Terminal);
    assert!(drawn(cx, handle, "tab-mute-").is_empty(), "a tab that speaks has no bell");
    right_press(cx, handle, "tab-1");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(has_line(&lines, "tab-menu-mute"), "the menu of a tab has the line Mute tab: {lines:?}");
    assert!(!has_line(&lines, "tab-menu-unmute"), "and not its other word: {lines:?}");
    assert!(top_of("tab-menu-pin") < top_of("tab-menu-mute"), "the line stands after Pin tab");
    assert!(top_of("tab-menu-mute") < top_of("tab-menu-close"), "and before the lines that close");
    click(cx, handle, "tab-menu-", "tab-menu-mute");
    assert!(muted_at(cx, &workspace, 1), "the line mutes the tab it was asked on");
    assert!(!muted_at(cx, &workspace, 0), "and no other tab");
    assert_eq!(drawn(cx, handle, "tab-mute-"), ["tab-mute-1"], "a crossed bell stands on the muted tab only");
    let (bell, close) = (crate::probe::drawn_of("tab-mute-1").expect("the bell is drawn"), crate::probe::drawn_of("tab-close-1").expect("the cross is drawn"));
    assert!(bell.0 + bell.2 <= close.0 + 0.5, "the bell stands before the cross and does not cover it: bell {bell:?}, cross {close:?}");
    right_press(cx, handle, "tab-1");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(has_line(&lines, "tab-menu-unmute"), "the menu of a muted tab says Unmute tab: {lines:?}");
    assert!(!has_line(&lines, "tab-menu-mute"), "and no longer Mute tab: {lines:?}");
    click(cx, handle, "tab-menu-", "tab-menu-unmute");
    assert!(!muted_at(cx, &workspace, 1), "Unmute tab lets the tab speak again");
    assert!(drawn(cx, handle, "tab-mute-").is_empty(), "and the bell goes");
}

#[gpui_kit::test]
fn the_menu_of_a_tab_in_the_side_list_has_the_same_line_and_its_row_wears_the_bell(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Vertical, NewTabOpens::Terminal);
    right_press(cx, handle, "side-tab-1");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(has_line(&lines, "tab-menu-mute"), "the menu of a row has the line Mute tab: {lines:?}");
    click(cx, handle, "tab-menu-", "tab-menu-mute");
    assert!(muted_at(cx, &workspace, 1));
    assert_eq!(drawn(cx, handle, "side-mute-"), ["side-mute-1"], "the row of the muted tab wears the crossed bell");
    assert!(drawn(cx, handle, "tab-mute-").is_empty(), "the strip is not there, and so is none of its bells");
}

#[gpui_kit::test]
fn a_muted_tab_tells_the_system_nothing_while_its_pane_stays_marked_and_a_tab_let_speak_again_is_told(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, told, _away) = scene(cx, true);
    let toned: Told = Rc::default();
    let log = toned.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tone(note) = event {
                log.borrow_mut().push((note.pane, note.kind));
            }
        })
        .detach();
    });
    mute(cx, &workspace, THREAD, true);
    assert!(cx.update(|cx| workspace.read(cx).pane_muted(THREAD)), "a pane of a muted tab is muted");
    assert!(!cx.update(|cx| workspace.read(cx).pane_muted(FRONT)), "the pane of another tab is not");
    prints(cx, &workspace, up());
    prints(cx, &workspace, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
    says(cx, &workspace, AgentState::Working, "");
    says(cx, &workspace, AgentState::Done, "all the tests pass");
    assert!(told.borrow().is_empty(), "the end of a turn of a muted tab reaches no banner: {:?}", told.borrow());
    assert!(toned.borrow().is_empty(), "and no sound: {:?}", toned.borrow());
    assert!(marked(cx, &workspace), "while its dot stays: the pane is marked for a look as before");
    says(cx, &workspace, AgentState::Waiting, "Permission: cargo test");
    assert!(told.borrow().is_empty(), "an ask of a muted tab is told to nobody either: {:?}", told.borrow());
    assert!(toned.borrow().is_empty());
    mute(cx, &workspace, THREAD, false);
    says(cx, &workspace, AgentState::Working, "");
    says(cx, &workspace, AgentState::Done, "all the tests pass");
    assert_eq!(*told.borrow(), [(THREAD, Kind::Finished)], "a tab that is let speak again is told as any is");
}

/// A saved tab of one pane.
fn saved_tab(pane: u32) -> TabState {
    TabState {
        root: NodeState::Leaf { pane, cwd: None },
        focused: pane,
        name: Some(format!("tab {pane}")),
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

#[gpui_kit::test]
fn the_layout_names_the_panes_of_a_muted_tab_and_a_closed_tab_is_forgotten(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Terminal);
    assert!(cx.update(|cx| workspace.read(cx).state(cx)).muted.is_empty(), "no tab is muted, so the layout keeps no list");
    mute(cx, &workspace, 12, true);
    let saved = cx.update(|cx| workspace.read(cx).state(cx));
    assert_eq!(saved.muted, [12], "the layout names the panes of the muted tab, and no other");
    let id = workspace.read_with(cx, |ws, _| ws.tabs[1].id);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_at(1, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(!workspace.read_with(cx, |ws, _| ws.tab_muted(id)), "a tab that was closed is not held as muted");
    assert!(cx.update(|cx| workspace.read(cx).state(cx)).muted.is_empty(), "and the layout no longer names it");
}

#[gpui_kit::test]
fn a_restart_mutes_the_tab_again_from_the_panes_the_layout_names(cx: &mut TestAppContext) {
    let state = State { server_id: 999_999, active: 0, tabs: vec![saved_tab(1), saved_tab(2), saved_tab(3)], muted: vec![2, 40], ..State::default() };
    let (_guard, _handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), 3);
    assert!(!muted_at(cx, &workspace, 0), "a tab that the list does not name speaks");
    assert!(muted_at(cx, &workspace, 1), "the tab whose pane the list names is muted again");
    assert!(!muted_at(cx, &workspace, 2), "and so is none of the others; a number that no tab has mutes nothing");
    let (leaves, written) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.tabs[1].root.leaves(), ws.state(cx).muted)
    });
    assert_eq!(written, leaves, "the next save names the panes the tab has now, as the server numbered them");
}

/// A layout of two columns and the axis that joins them, for a tab with more than one pane.
fn two_panes(first: u32, second: u32) -> TabState {
    TabState {
        root: NodeState::Split {
            axis: AxisState::Columns,
            ratio: 0.5,
            first: Box::new(NodeState::Leaf { pane: first, cwd: None }),
            second: Box::new(NodeState::Leaf { pane: second, cwd: None }),
        },
        ..saved_tab(first)
    }
}

#[gpui_kit::test]
fn a_tab_of_two_panes_is_muted_by_either_of_them(cx: &mut TestAppContext) {
    let state = State { server_id: 999_999, active: 0, tabs: vec![two_panes(1, 2), saved_tab(3)], muted: vec![2], ..State::default() };
    let (_guard, _handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    assert!(muted_at(cx, &workspace, 0), "the tab that has pane 2 is muted, and so is its other pane");
    let panes = workspace.read_with(cx, |ws, _| ws.tabs[0].root.leaves());
    assert!(panes.iter().all(|pane| workspace.read_with(cx, |ws, _| ws.pane_muted(*pane))), "every pane of the tab is muted");
    assert!(!muted_at(cx, &workspace, 1));
}
