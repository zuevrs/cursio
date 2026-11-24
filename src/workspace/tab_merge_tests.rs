//! A whole tab put into the tab in front (b3319, `tab_merge.rs`): how the two arrangements become one, that the panes and the tab that goes are accounted for, the line of the menu of a tab that does it
//! (it is not in the menu of the tab that is in front) and the offer that a carried tab has over the panes. The drop on the offer is one line that calls the same method as the menu's line.

use super::door_tests::{quiet_workspace, tab_of};
use super::plus_door_tests::right_press;
use super::popover_kit::{click, drawn, window};
use super::tab_hook::Carry;
use super::tab_merge::merged;
use super::*;
use crate::config::{NewTabOpens, TabsLayout};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// The panes `ids` side by side, as a tab of them is made.
fn chain(ids: &[PaneId]) -> Node {
    match ids {
        [only] => Node::Leaf(*only),
        [first, rest @ ..] => Node::Split { axis: Axis::Columns, ratio: 0.5, first: Box::new(Node::Leaf(*first)), second: Box::new(chain(rest)), placed: false },
        [] => unreachable!("a tab has a pane"),
    }
}

/// The share of the room that the panes in front keep when `joining` is put beside them, with the panes of each side checked on the way.
fn share(front: &Node, joining: &Node) -> f32 {
    match merged(front, joining) {
        Node::Split { axis: Axis::Columns, ratio, first, second, .. } => {
            assert_eq!(first.leaves(), front.leaves(), "the panes that were in front stand first");
            assert_eq!(second.leaves(), joining.leaves(), "and the panes that joined stand after them");
            ratio
        }
        other => panic!("two columns were wanted: {other:?}"),
    }
}

#[test]
fn two_arrangements_become_one_side_by_side_and_the_side_with_more_panes_has_more_room_but_neither_is_a_sliver() {
    let (one, two, six) = (chain(&[1]), chain(&[2, 3]), chain(&[7, 8, 9, 10, 11, 12]));
    assert_eq!(merged(&two, &one).leaves(), [2, 3, 1], "the panes that were in front first, each arrangement as it was");
    let (fewer, equal, more) = (share(&one, &two), share(&one, &chain(&[9])), share(&two, &one));
    assert!(fewer < equal && equal < more, "the more panes a side has the more room it keeps: {fewer} {equal} {more}");
    assert!(share(&one, &six) > 0.2 && share(&six, &one) < 0.8, "a tab of one pane joining a tab of six does not leave either a sliver");
}

/// Three tabs, alpha (pane 11), beta (panes 12 and 14 side by side) and gamma (pane 13), along the top or at the side, with alpha in front.
fn three_tabs(cx: &mut TestAppContext, layout: TabsLayout) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, gpui_kit::Entity<Workspace>) {
    let made = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        ws.config.new_tab = Some(NewTabOpens::Terminal);
        tab_of(&mut ws, &[11], "alpha", window, cx);
        tab_of(&mut ws, &[12, 14], "beta", window, cx);
        tab_of(&mut ws, &[13], "gamma", window, cx);
        ws
    });
    cx.update_window(made.1, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    made
}

/// The names of the tabs in the order they stand in, and the place of the tab in front.
fn order(cx: &mut TestAppContext, workspace: &gpui_kit::Entity<Workspace>) -> (Vec<String>, usize) {
    workspace.read_with(cx, |ws, _| (ws.tabs.iter().map(|tab| tab.name.clone().unwrap_or_default()).collect(), ws.active))
}

/// The tab at `ix` is put into the tab in front, as the line of the menu and the drop on the offer do it.
fn merge(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &gpui_kit::Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let tab = ws.tabs[ix].id;
            ws.merge_tab_into_front(tab, window, cx);
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_tab_goes_into_the_tab_in_front_with_every_pane_it_has_and_that_tab_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_tabs(cx, TabsLayout::Horizontal);
    merge(cx, handle, &workspace, 1);
    assert_eq!(order(cx, &workspace), (vec!["alpha".to_string(), "gamma".to_string()], 0), "beta is gone, the others keep their order and the window stays on the tab in front");
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.tabs[0].root.leaves(), [11, 12, 14], "alpha has its own pane first and then beta's two");
        assert_eq!(ws.tabs[0].focused, 11, "the pane that had the keyboard keeps it");
        assert_eq!((ws.tab_of_pane(12), ws.tab_of_pane(14), ws.tab_of_pane(13)), (Some(0), Some(0), Some(1)), "the panes of beta are in alpha, and gamma's is where it was");
    });
}

#[gpui_kit::test]
fn the_tab_in_front_is_found_by_its_id_when_the_tab_that_goes_stands_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_tabs(cx, TabsLayout::Horizontal);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.active = 2;
            cx.notify();
        })
    });
    merge(cx, handle, &workspace, 0);
    assert_eq!(order(cx, &workspace), (vec!["beta".to_string(), "gamma".to_string()], 1), "alpha went into gamma, which moved up a place and is still in front");
    workspace.read_with(cx, |ws, _| assert_eq!(ws.tabs[1].root.leaves(), [13, 11], "gamma's pane first, then alpha's"));
}

#[gpui_kit::test]
fn the_tab_in_front_is_not_put_into_itself_and_a_tab_that_is_not_there_is_left_alone(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_tabs(cx, TabsLayout::Horizontal);
    merge(cx, handle, &workspace, 0);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.merge_tab_into_front(9999, window, cx))).expect("the window is open");
    assert_eq!(order(cx, &workspace), (vec!["alpha".to_string(), "beta".to_string(), "gamma".to_string()], 0));
    workspace.read_with(cx, |ws, _| assert_eq!(ws.tabs[0].root.leaves(), [11]));
}

#[gpui_kit::test]
fn the_menu_of_a_tab_behind_has_the_line_that_puts_it_into_the_tab_in_front_and_the_tab_in_front_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_tabs(cx, TabsLayout::Horizontal);
    right_press(cx, handle, "tab-0");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(!lines.contains(&"tab-menu-into-front".to_string()), "the tab in front is in the tab in front already: {lines:?}");
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.sidebar.menu = None;
            cx.notify();
        })
    });
    right_press(cx, handle, "tab-1");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(lines.contains(&"tab-menu-into-front".to_string()), "the menu of a tab behind has the line: {lines:?}");
    click(cx, handle, "tab-menu-", "tab-menu-into-front");
    assert_eq!(order(cx, &workspace), (vec!["alpha".to_string(), "gamma".to_string()], 0), "beta went into alpha");
    workspace.read_with(cx, |ws, _| assert_eq!(ws.tabs[0].root.leaves(), [11, 12, 14]));
}

#[gpui_kit::test]
fn a_tab_that_is_carried_has_an_offer_over_the_panes_unless_it_is_the_one_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_tabs(cx, TabsLayout::Horizontal);
    let carry = |cx: &mut TestAppContext, ix: usize| {
        cx.update(|cx| {
            workspace.update(cx, |ws, cx| {
                let tab = ws.tabs[ix].id;
                // A carry that is told by hand and no drag (`Carry::dragging`) is nobody's to end, so the frames that follow do not take it away.
                ws.sidebar.carry = Some(Carry::new(tab, false));
                cx.notify();
            })
        })
    };
    assert!(drawn(cx, handle, "tab-offer").is_empty(), "no tab is carried, and the panes offer nothing");
    carry(cx, 1);
    assert_eq!(drawn(cx, handle, "tab-offer"), ["tab-offer"], "beta is carried and is not in front");
    carry(cx, 0);
    assert!(drawn(cx, handle, "tab-offer").is_empty(), "alpha is in front: there is nothing to put it into");
}
