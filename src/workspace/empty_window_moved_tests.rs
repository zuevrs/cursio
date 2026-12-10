//! What the window says when the tab that it had went out to a window of its own (`move_pane_to_window`). It was left with no tab and said nothing, which reads as the
//! agent being gone; it says where the tab is and that closing that window brings it back. The test windows are GPUI's test platform; the second window is made as the move makes it.

use super::agent_window_move_tests::{move_it, three_tabs};
use super::agent_window_tests::{a_first_window, draw, give_a_tab};
use super::*;
use gpui_kit::TestAppContext;

fn says(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<&'static str> {
    cx.update(|cx| workspace.read(cx).empty_first_sentence())
}

#[gpui_kit::test]
fn a_window_that_the_move_of_its_tab_left_empty_says_where_the_tab_is_and_one_that_was_closed_down_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, first) = a_first_window(cx);
    assert_eq!(says(cx, &first), None, "a window that has lost no tab to another window has nothing to say of one");

    give_a_tab(cx, handle, &first, 1);
    assert!(move_it(cx, handle, &first, 1), "the tab is out");
    draw(cx, handle);
    assert!(cx.update(|cx| first.read(cx).is_empty_window()), "the window is left with no tab");
    let one = says(cx, &first).expect("a window that lost its tab to another window says where it is");
    assert!(one.contains("window of its own") && one.contains("brings it back"), "the one tab that is out is said to be in a window of its own: {one}");
}

#[gpui_kit::test]
fn a_window_whose_tabs_all_went_out_says_so_of_all_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    for pane in [1, 2, 3] {
        assert!(move_it(cx, handle, &first, pane), "the tab of pane {pane} is out");
    }
    draw(cx, handle);
    assert!(cx.update(|cx| first.read(cx).is_empty_window()), "the window is left with no tab");
    let all = says(cx, &first).expect("a window that lost its tabs to other windows says where they are");
    assert!(all.contains("windows of their own") && all.contains("its tab"), "the tabs are said to be in windows of their own: {all}");
}
