//! Where the keyboard goes when the pane that has it closes or is parked: back to the pane it was in before, which is where the person came from, and only when the tab has no such pane to
//! the one beside it (`move_pane::focus_after`, the order of the panes that had the keyboard in `pane_trail.rs`). GPUI's test window with the panes of one tab; no look is read.

use super::park_window_tests::{leaves, open, parked, run};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The person goes to `pane`: the keyboard is put in it, as a click in it or a key that steps to it does.
fn go_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    run(cx, handle, view, |ws, window, cx| ws.focus_pane(pane, window, cx));
}

/// The pane that the tab in front says has the keyboard, and whether the keyboard is really in it.
fn keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> (PaneId, bool) {
    cx.update_window(handle, |_, window, cx| {
        let ws = view.read(cx);
        let pane = ws.tabs[ws.active].focused;
        (pane, ws.panes[&pane].view.read(cx).focus.contains_focused(window, cx))
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_pane_that_closes_gives_the_keyboard_back_to_the_pane_the_person_came_from(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    // The person works in 3, goes to 1, and from there to 2: the pane that stands after 2 is not the one that 2 was reached from.
    for pane in [3, 1, 2] {
        go_to(cx, handle, &view, pane);
    }
    assert_eq!(keyboard(cx, handle, &view), (2, true));
    run(cx, handle, &view, |ws, window, cx| ws.request_close_pane(2, false, window, cx));
    assert_eq!(leaves(cx, &view, 0), vec![1, 3], "the pane is gone");
    assert_eq!(keyboard(cx, handle, &view), (1, true), "the keyboard is in the pane the person came from, and really there");
}

#[gpui_kit::test]
fn the_last_pane_of_a_tab_that_closes_gives_the_keyboard_to_the_one_before_it_in_use_and_not_in_place(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    // The person works in 2, then in 1, and goes to 3, the last pane: the one before it in the row is 2, and the one before it in use is 1.
    for pane in [2, 1, 3] {
        go_to(cx, handle, &view, pane);
    }
    run(cx, handle, &view, |ws, window, cx| ws.request_close_pane(3, false, window, cx));
    assert_eq!(keyboard(cx, handle, &view), (1, true));
}

#[gpui_kit::test]
fn a_pane_that_does_not_have_the_keyboard_closes_and_the_keyboard_stays_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    for pane in [3, 1, 2] {
        go_to(cx, handle, &view, pane);
    }
    run(cx, handle, &view, |ws, window, cx| ws.request_close_pane(1, false, window, cx));
    assert_eq!(leaves(cx, &view, 0), vec![2, 3]);
    assert_eq!(keyboard(cx, handle, &view), (2, true), "the person did not leave the pane they were in");
}

#[gpui_kit::test]
fn a_pane_that_is_parked_gives_the_keyboard_back_to_the_pane_the_person_came_from(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    for pane in [3, 1, 2] {
        go_to(cx, handle, &view, pane);
    }
    run(cx, handle, &view, |ws, window, cx| assert!(ws.park_pane(2, window, cx)));
    assert_eq!(parked(cx, &view), vec![2]);
    assert_eq!(keyboard(cx, handle, &view), (1, true), "the keyboard is in the pane the person came from, not in the one after the parked pane");
}
