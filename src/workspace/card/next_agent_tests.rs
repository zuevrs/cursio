//! Go to the next agent and Go to the previous agent (b3590): a key walks the agents of the window one by one, in the order of the tabs, and goes round at the ends. The key is
//! the arrow's own where the keyboard types (a field of the window, a Thread's input), so it does nothing there. Real keys, in a window of GPUI's test platform with stand-in
//! panes.

use super::session_flat_tests::panel_at_work;
use super::session_keys_tests::{focus_the_list, press_key};
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The pane that is in front.
fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// Three agents, each in a tab of its own with the first in front, and the keyboard in the list of the Sessions panel, which no key of this file belongs to.
fn three(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = panel_at_work(cx, &[("One", "Claude"), ("Two", "Claude"), ("Three", "Claude")], Vec::new());
    spots(cx, handle, "session-");
    focus_the_list(cx, handle, &view);
    (guard, handle, view)
}

#[gpui_kit::test]
fn alt_down_goes_to_the_next_agent_and_alt_up_to_the_one_before_and_both_go_round_the_ends(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three(cx);
    assert_eq!(front(cx, &view), 1, "the first agent is in front");
    press_key(cx, handle, "alt-down");
    assert_eq!(front(cx, &view), 2, "the next agent");
    press_key(cx, handle, "alt-down");
    assert_eq!(front(cx, &view), 3);
    press_key(cx, handle, "alt-down");
    assert_eq!(front(cx, &view), 1, "past the last agent it is the first again");
    press_key(cx, handle, "alt-up");
    assert_eq!(front(cx, &view), 3, "before the first agent it is the last");
    press_key(cx, handle, "alt-up");
    assert_eq!(front(cx, &view), 2, "and the one before that");
}

#[gpui_kit::test]
fn the_keys_are_left_to_the_field_that_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three(cx);
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.filter_field().cloned().expect("the panel has its filter");
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    press_key(cx, handle, "alt-down");
    assert_eq!(front(cx, &view), 1, "alt with an arrow moves the caret of a field by words: no agent is gone to");
    press_key(cx, handle, "alt-up");
    assert_eq!(front(cx, &view), 1);
}
