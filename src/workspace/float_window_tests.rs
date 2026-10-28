//! Floating panes in a window (`float/`, `build81`): a pane that pops out of its tab's split stays one of the tab's panes, and every place that
//! asks a tab "which panes are yours" gets it. GPUI's test window and the real key map. What is carried by the pointer (a head dragged to a
//! corner) is run by `pip_gui.sh` in the real window.

use super::door_tests::{quiet_workspace, tab_of};
use super::float::{Corner, Hand};
use super::popover_kit::window;
use super::*;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs of `tabs` (each a row of its panes, the first pane with the keyboard), the first one in front, drawn once.
pub(super) fn open(cx: &mut TestAppContext, tabs: &[&[PaneId]]) -> Scene {
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|ids| ids.to_vec()).collect();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for (n, ids) in tabs.iter().enumerate() {
            tab_of(&mut ws, ids, &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Runs `f` on the workspace with its window, as a command of the window does.
pub(super) fn run<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R) -> R {
    let out = cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| f(ws, window, cx))).expect("the window is open");
    settle(cx, handle);
    out
}

fn working() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: Some("Running tests".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// Pane 2 of the tab `[1, 2, 3]` popped out, with the keyboard in it.
pub(super) fn with_a_float(cx: &mut TestAppContext) -> Scene {
    let scene = open(cx, &[&[1, 2, 3], &[4]]);
    run(cx, scene.1, &scene.2, |ws, window, cx| {
        ws.tabs[0].focused = 2;
        assert!(ws.pop_out(2, window, cx));
    });
    scene
}

#[gpui_kit::test]
fn a_pane_pops_out_of_the_split_and_stays_one_of_its_tabs_panes_with_its_program(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = with_a_float(cx);
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = &ws.tabs[0];
        assert_eq!(tab.root.leaves(), vec![1, 3], "the tiled panes share the room the float left");
        assert_eq!(ws.float.panes(tab), vec![1, 3, 2], "the tab's panes are the tiled ones and then its floats");
        assert!(ws.panes.contains_key(&2), "the pane stays the window's, with its program, name and colour");
        let float = ws.float.get(tab.id, 2).expect("pane 2 floats");
        assert_eq!(float.corner, Corner::BottomRight);
        assert_eq!(float.owner, 3, "it floats over the pane that grew into its place");
        let home = float.home.expect("it knows where it came from");
        assert_eq!((home.beside, home.corner), (3, Corner::BottomRight));
        assert_eq!(tab.focused, 2, "the pane that had the keyboard keeps it");
        assert_eq!(ws.float_hand(2), Hand::Return);
        assert_eq!(ws.float_hand(1), Hand::PopOut, "a tiled pane is offered the pop out while two stand in the split");
    });
}

#[gpui_kit::test]
fn a_float_goes_back_where_it_left_only_while_it_still_sits_where_it_popped_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.return_to_split(2, window, cx)));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 2, 3], "back in the place it left, between its old neighbours");
        assert!(ws.float.is_empty());
        assert_eq!(ws.tabs[0].focused, 2);
    });
    // Popped out again, thrown to another corner, it docks beside the pane that is under it instead.
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out(2, window, cx));
        let tab = ws.tabs[0].id;
        ws.float.get_mut(tab, 2).expect("floating").corner = Corner::TopLeft;
        assert!(ws.return_to_split(2, window, cx));
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        let mut leaves = ws.tabs[0].root.leaves();
        leaves.sort();
        assert_eq!(leaves, vec![1, 2, 3]);
        assert!(ws.float.is_empty());
    });
}

/// The walkers: each place that asks a tab for its panes, asked with a float in it. A float that these missed would run without being counted,
/// named, listed, saved or ended.
#[gpui_kit::test]
fn every_place_that_asks_a_tab_for_its_panes_gets_the_float_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, _, cx| {
        ws.panes[&2].terminal.update(cx, |terminal, _| terminal.status = Some(working()));
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tab_of_pane(2), Some(0), "the pane is found in its tab (move_pane, menus)");
        assert!(ws.agents(cx).iter().any(|agent| agent.key.1 == 2), "the rail lists the agent of a float");
        assert!(ws.front_panes().iter().any(|key| key.1 == 2), "the jump key does not take the person where they already look");
        assert!(ws.history_report(cx).contains("pane 2:"), "the history of the pane is tuned with the tab's");
        assert_eq!(ws.pane_name(2, cx), "tab 0", "it is called what its tab is called");
        assert!(ws.program_lines(0, &ws.agents(cx), cx).iter().any(|line| line.pane == 2), "the card of the tab lists what runs in it");
        assert!(ws.tab_has_agent(0, &ws.agents(cx), cx), "the tab has an agent: it is on the Board");
    });
    // Closing the tab asks first: an agent works in the float, which is in no tree.
    run(cx, handle, &view, |ws, window, cx| ws.request_close_tab_with(0, false, window, cx));
    cx.update(|cx| assert_eq!(view.read(cx).tabs.len(), 2, "the first press only asks: the agent of the float is at work"));
    // And quitting asks too.
    run(cx, handle, &view, |ws, _, cx| assert!(!ws.confirm_quit_and_end(cx), "an agent at work in a float is counted"));
}

#[gpui_kit::test]
fn focusing_a_float_never_renames_its_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    let (before, lead) = cx.update(|cx| {
        let ws = view.read(cx);
        (ws.tab_label(0, cx), ws.float.lead(&ws.tabs[0]))
    });
    assert_eq!(lead, 3, "the pane that names the tab is the one the float floats over while the float has the keyboard");
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(1, window, cx));
    cx.update(|cx| assert_eq!(view.read(cx).tab_label(0, cx), before, "and the name is the same when the keyboard is elsewhere"));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(2, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs[0].focused, 2, "a float can be focused as any pane");
        assert_eq!(ws.tab_label(0, cx), before);
    });
}

#[gpui_kit::test]
fn closing_a_float_gives_the_keyboard_back_to_the_pane_it_floated_over_and_leaves_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| ws.close_pane_by_id(2, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_empty(), "no float is left");
        assert!(!ws.panes.contains_key(&2), "its program was ended with it");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 3]);
        assert_eq!(ws.tabs[0].focused, 3, "the keyboard is in the pane it floated over");
    });
}

#[gpui_kit::test]
fn the_last_tiled_pane_closed_docks_the_first_float_and_the_tab_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[3]]);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.pop_out(2, window, cx)));
    run(cx, handle, &view, |ws, window, cx| ws.close_pane_by_id(1, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), 2, "the tab did not end with its last tiled pane");
        assert_eq!(ws.tabs[0].root.leaves(), vec![2], "the float joined the split");
        assert!(ws.float.is_empty());
        assert!(!ws.panes.contains_key(&1));
    });
}

#[gpui_kit::test]
fn closing_the_tab_ends_every_pane_of_it_the_floats_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| ws.close_tab_at(0, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_empty());
        for gone in [1, 2, 3] {
            assert!(!ws.panes.contains_key(&gone), "pane {gone} was ended with its tab");
        }
        assert!(ws.panes.contains_key(&4));
    });
}

#[gpui_kit::test]
fn a_float_goes_to_the_pile_and_is_dealt_back_into_the_split_never_as_a_float(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.park_pane(2, window, cx)));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.parked_panes, vec![2]);
        assert!(ws.float.is_empty(), "a parked pane floats no more");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 3]);
        assert_eq!(ws.tabs[0].focused, 3, "the keyboard went back to the pane it floated over");
    });
    run(cx, handle, &view, |ws, window, cx| assert!(ws.deal_back(2, window, cx)));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.tabs[0].root.contains(2), "the card is dealt into the split");
        assert!(ws.float.is_empty());
    });
}

#[gpui_kit::test]
fn move_to_a_tab_makes_a_tiled_pane_of_a_float(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    let other = cx.update(|cx| view.read(cx).tabs[1].id);
    run(cx, handle, &view, |ws, window, cx| ws.move_pane_to_tab(2, other, false, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.tabs[1].root.contains(2), "it is a tiled pane of the tab it was moved to");
        assert!(ws.float.is_empty());
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 3]);
    });
}

#[gpui_kit::test]
fn break_out_makes_a_tab_of_its_own_of_a_float(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| ws.break_pane_out(2, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), 3, "a tab of its own was made");
        assert!(ws.tabs.iter().any(|tab| tab.root.leaves() == vec![2]));
        assert!(ws.float.is_empty());
    });
}

#[gpui_kit::test]
fn a_tab_keeps_three_floats_at_most_and_each_takes_the_next_free_corner(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out(2, window, cx));
        assert!(ws.pop_out(3, window, cx));
        assert!(ws.pop_out(4, window, cx));
        assert_eq!(ws.float_hand(5), Hand::Cannot("A tab keeps three floating panes at most"));
        assert!(!ws.pop_out(5, window, cx), "a fourth does not pop out");
        let corners: Vec<Corner> = ws.float.of(ws.tabs[0].id).iter().map(|float| float.corner).collect();
        assert_eq!(corners, vec![Corner::BottomRight, Corner::BottomLeft, Corner::TopRight], "each takes the next free corner");
    });
}

#[gpui_kit::test]
fn the_last_tiled_pane_of_a_tab_cannot_float(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out(2, window, cx));
        assert_eq!(ws.float_hand(1), Hand::Cannot("A tab keeps one pane in its split"), "the last tiled pane cannot float");
        assert!(!ws.pop_out(1, window, cx));
        assert_eq!(ws.tabs[0].root.leaves(), vec![1]);
    });
}

#[gpui_kit::test]
fn the_floats_are_saved_with_their_tab_and_a_fresh_server_gives_them_back(cx: &mut TestAppContext) {
    let (guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, _, _| {
        let tab = ws.tabs[0].id;
        ws.float.get_mut(tab, 2).expect("floating").corner = Corner::TopLeft;
    });
    let mut state = cx.update(|cx| view.read(cx).state(cx));
    assert_eq!(state.tabs[0].floats.len(), 1);
    assert_eq!((state.tabs[0].floats[0].pane, state.tabs[0].floats[0].corner.as_str()), (2, "top-left"));
    assert_eq!(state.tabs[0].focused, 2, "the keyboard in a float is saved as it is");
    // The file says the same after a trip through its text.
    let text = serde_json::to_string(&state).expect("the layout is text");
    let read: State = serde_json::from_str(&text).expect("and is read back");
    assert_eq!(read.tabs[0].floats, state.tabs[0].floats);
    // A fresh server: every pane is made again, and the float is one of them. A test holds one window lock at a time.
    state.server_id = 999_999;
    drop(guard);
    let (_g, _h, again) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    cx.update(|cx| {
        let ws = again.read(cx);
        let tab = &ws.tabs[0];
        let floats = ws.float.of(tab.id);
        assert_eq!(floats.len(), 1, "the float came back");
        assert_eq!(floats[0].corner, Corner::TopLeft);
        assert_eq!(tab.root.leaves().len(), 2, "with the two panes that were tiled");
        assert!(ws.panes.contains_key(&floats[0].pane));
        assert!(!tab.root.contains(floats[0].pane));
        assert!(tab.root.contains(floats[0].owner), "it floats over a tiled pane of its own tab");
    });
}

#[gpui_kit::test]
fn a_layout_from_before_has_no_floats_and_reads_as_it_did(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    let state = cx.update(|cx| view.read(cx).state(cx));
    let text = serde_json::to_string(&state).expect("the layout is text");
    assert!(!text.contains("floats"), "a tab with no floats writes none: the file is what it was");
    let read: State = serde_json::from_str(&text).expect("read back");
    assert!(read.tabs[0].floats.is_empty());
    let _ = handle;
}

#[gpui_kit::test]
fn a_tab_too_narrow_for_floats_docks_them_in_a_tree_made_for_the_layout_only(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = with_a_float(cx);
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = &ws.tabs[0];
        let tree = ws.float.docked_tree(tab, Rect::new(0.0, 0.0, 500.0, 600.0));
        let mut leaves = tree.leaves();
        leaves.sort();
        assert_eq!(leaves, vec![1, 2, 3], "the float is a pane of the layout while the tab is narrow");
        assert_eq!(tab.root.leaves(), vec![1, 3], "and the tab's own tree is not touched");
        assert_eq!(ws.float.of(tab.id).len(), 1, "so the float is still a float when the tab is wide again");
    });
}
