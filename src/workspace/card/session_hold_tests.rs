//! The Sessions panel holds its rows still under the pointer (`b2855`, his A1011b): the rows of the agents at work stand in the one order of agents (what asks, what failed, what finished
//! unseen, what carries on: `running_shown`), and a row whose agent began to ask went to the top of the list while the pointer was on its way to the row that had been there. The order that
//! the rows have when the pointer comes onto the list is the order they keep for as long as it stays on it (`hold_still`), and the list settles in the first frame after the pointer left.
//!
//! The other half of the row (a working or an unread session comes first) is what the list already was: the rows at work come first, then the pinned sessions, then the others newest first
//! (`session_flat_tests`, build4_left_sidebar group 3).

use super::session_flat_tests::panel_at_work;
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, MouseMoveEvent, PlatformInput, TestAppContext};

/// The panes whose rows the list has at its top, in the order of the rows: what the window walks and counts (`running_shown`).
fn at_work(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let root = ws.sessions_root().expect("the panel is of a folder");
        ws.running_shown(&root, cx).into_iter().map(|line| line.agent.key.1).collect()
    })
}

/// The agent in the pane asks for the person, or works again.
fn says(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, state: crate::wire::AgentState) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| {
            if let Some(status) = terminal.status.as_mut() {
                status.state = state;
            }
        });
        view.update(cx, |_, cx| cx.notify());
    });
}

/// The pointer is at (`x`, `y`) of the window with no button down, and two frames are drawn: the first tells the window of the news, the second is the one that has it.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        let _ = window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::none() }), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_rows_at_work_keep_their_places_while_the_pointer_is_on_the_list_and_settle_when_it_leaves(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_at_work(cx, &[("Alpha", "claude"), ("Beta", "codex"), ("Gamma", "omp")], Vec::new());
    // The panel's own frames: the list is drawn and has a place.
    let places = spots(cx, handle, "card-sessions");
    let list = places["card-sessions-list"];
    assert_eq!(at_work(cx, &view), [1, 2, 3], "three agents at work, all alike: the order of the tabs");

    // The pointer comes onto the list.
    point_at(cx, handle, (list[0] + list[2] / 2.0, list[1] + list[3] / 2.0));
    assert_eq!(at_work(cx, &view), [1, 2, 3], "coming onto the list moves nothing");

    // The last agent asks: live it would be the first row. Under the pointer it stays where it is.
    says(cx, &view, 3, crate::wire::AgentState::Waiting);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert_eq!(at_work(cx, &view), [1, 2, 3], "the row that began to ask stays under the pointer");

    // The pointer leaves for the panes: the first frame after it puts the rows in the order that they have now.
    point_at(cx, handle, (900.0, 600.0));
    assert_eq!(at_work(cx, &view), [3, 1, 2], "the list settles when the pointer leaves: what asks comes first");

    // The list that the pointer is not on follows the agents as it always did.
    says(cx, &view, 3, crate::wire::AgentState::Working);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert_eq!(at_work(cx, &view), [1, 2, 3], "off the list the order follows what the agents say");
}
