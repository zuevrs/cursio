//! Where an agent that was taken out of a window comes back to when the tabs of that window change while it is out (b4926): a tab that is opened or closed before its place moves the place with the
//! tabs, so that the agent stands between the tabs it stood between and not a place or two off. The number that was worked out when it went (`Seat::at`) knew nothing of them.

use super::super::agent_window_move_tests::{five_tabs, move_it, press_the_red_button, seat_of, tab_panes, three_tabs};
use super::super::agent_window_tests::give_a_tab;
use super::*;
use crate::config::State;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A tab of one screen at the front of the window, as a tab that a person opens before the others stands.
fn open_in_front(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    give_a_tab(cx, handle, workspace, id);
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.tabs.rotate_right(1);
            ws.active = (ws.active + 1) % ws.tabs.len();
        })
    });
}

/// The layout of the tabs as the window would save it, one value for each tab.
fn saved(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<serde_json::Value> {
    let state: State = cx.update(|cx| workspace.read(cx).state(cx));
    state.tabs.iter().map(|tab| serde_json::to_value(&tab.root).expect("a layout")).collect()
}

#[gpui_kit::test]
fn a_tab_opened_before_its_place_moves_the_place_of_an_agent_that_is_out_and_the_layout_says_so_too(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    let (agent, _) = seat_of(cx, &first, 2);
    open_in_front(cx, handle, &first, 4);
    assert_eq!(tab_panes(cx, &first), vec![vec![4], vec![1], vec![3]], "the tab is in front, and the agent is out");
    let layout = saved(cx, &first);
    press_the_red_button(cx, agent);
    assert_eq!(tab_panes(cx, &first), vec![vec![4], vec![1], vec![2], vec![3]], "the agent is back between the two tabs that it stood between");
    assert_eq!(saved(cx, &first), layout, "what a quit would have saved while it was out is what its coming back gives");
}

#[gpui_kit::test]
fn a_tab_closed_before_its_place_does_not_send_an_agent_that_is_out_a_place_on(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    give_a_tab(cx, handle, &first, 4);
    give_a_tab(cx, handle, &first, 5);
    assert!(move_it(cx, handle, &first, 2));
    let (agent, _) = seat_of(cx, &first, 2);
    // The only tab that stood before it goes, and the agent stood first among those that are left.
    let _ = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.close_tab_at(0, window, cx)));
    assert_eq!(tab_panes(cx, &first), vec![vec![3], vec![4], vec![5]]);
    press_the_red_button(cx, agent);
    assert_eq!(tab_panes(cx, &first), vec![vec![2], vec![3], vec![4], vec![5]], "it stands before the tab it stood before");
}

#[gpui_kit::test]
fn two_agents_that_are_out_keep_their_places_among_the_tabs_that_come_and_go_and_come_back_in_either_order(cx: &mut TestAppContext) {
    for back_in_the_order_they_went in [true, false] {
        let (_guard, handle, first) = five_tabs(cx);
        assert!(move_it(cx, handle, &first, 2));
        assert!(move_it(cx, handle, &first, 4));
        open_in_front(cx, handle, &first, 6);
        let _ = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.close_tab_at(1, window, cx)));
        assert_eq!(tab_panes(cx, &first), vec![vec![6], vec![3], vec![5]], "a tab in front, and the first screen closed");
        let ((two, _), (four, _)) = (seat_of(cx, &first, 2), seat_of(cx, &first, 4));
        let (one_then, other) = if back_in_the_order_they_went { (two, four) } else { (four, two) };
        press_the_red_button(cx, one_then);
        press_the_red_button(cx, other);
        assert_eq!(
            tab_panes(cx, &first),
            vec![vec![6], vec![2], vec![3], vec![4], vec![5]],
            "the first Thread is before the third screen and the second after it, whichever came back first (in the order they went: {back_in_the_order_they_went})"
        );
    }
}
