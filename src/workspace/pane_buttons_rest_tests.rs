//! The tools of a pane's head at rest (`pane_buttons_at_rest`, b3452; Rex Beta draws them faint where this window draws them clear until the pointer is on the head).
//! How faint they are is not pinned here: the window is asked which heads draw the box that holds their tools at rest (it is a probe of its own, `pane-tools-rest-PANE`, and
//! there is one only for a head whose tools rest), for the setting and the head's own setting are the things that decide it. The window is GPUI's test platform.

use super::chrome_window_tests::scene;
use super::pane_view::tools_rest;
use super::popover_kit::spots;
use crate::config::PaneHeadShows;
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};

#[test]
fn the_tools_rest_in_sight_only_where_they_were_asked_for_and_the_head_is_not_held_whole_or_gone_already() {
    assert!(tools_rest(true, false, false), "asked for, a head that waits for the pointer: they rest in sight");
    assert!(!tools_rest(false, false, false), "as the window always was");
    assert!(!tools_rest(true, true, false), "a head that is held whole (a menu of the pane is open, or `pane_head` is `always`) draws its tools at full strength");
    assert!(!tools_rest(true, false, true), "a head that is not drawn (`pane_head` hidden, the pane asks nothing) has no tools in sight");
}

/// The settings as the file would say them, and a frame drawn with them.
fn set(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, rest: bool, head: PaneHeadShows) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.pane_buttons_at_rest = rest;
            ws.config.pane_head = head;
            cx.notify();
        })
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The pointer is at this point of the window, as a hand puts it, and the frames after it are drawn.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A point of the body of the pane, well under its head.
fn in_the_body_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> (f32, f32) {
    let rect = cx.update(|cx| workspace.read(cx).layout.rect_of(pane)).expect("the pane is drawn");
    (rect.x + rect.w / 2.0, rect.y + rect.h - 60.0)
}

fn resting(cx: &mut TestAppContext, handle: AnyWindowHandle) -> std::collections::BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "pane-tools-rest-")
}

#[gpui_kit::test]
fn with_the_switch_on_the_tools_of_every_head_rest_in_sight_while_the_pointer_is_elsewhere(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92, 93], None, None);
    let away = in_the_body_of(cx, &workspace, 91);
    point_at(cx, handle, away);
    assert!(resting(cx, handle).is_empty(), "as the window always was: the tools wait for the pointer and no box of them rests");
    set(cx, handle, &workspace, true, PaneHeadShows::Hover);
    point_at(cx, handle, away);
    let found = resting(cx, handle);
    for pane in [91, 92, 93] {
        assert!(found.contains_key(&format!("pane-tools-rest-{pane}")), "the tools of the head of {pane} rest in sight: {found:?}");
    }
    assert_eq!(found.len(), 3, "and no more than the three heads have a box of tools at rest: {found:?}");
    set(cx, handle, &workspace, false, PaneHeadShows::Hover);
    point_at(cx, handle, away);
    assert!(resting(cx, handle).is_empty(), "and with the switch off again they wait for the pointer");
}

#[gpui_kit::test]
fn a_head_that_is_held_whole_or_not_drawn_has_no_resting_tools_and_the_hover_head_has_them_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    let away = in_the_body_of(cx, &workspace, 91);
    set(cx, handle, &workspace, true, PaneHeadShows::Always);
    point_at(cx, handle, away);
    assert!(resting(cx, handle).is_empty(), "`always` draws every head whole, and its tools at full strength: nothing rests");
    set(cx, handle, &workspace, true, PaneHeadShows::Hidden);
    point_at(cx, handle, away);
    assert!(resting(cx, handle).is_empty(), "`hidden` draws no head where its pane asks nothing, and a head that is not drawn has no tools in sight");
    set(cx, handle, &workspace, true, PaneHeadShows::Hover);
    point_at(cx, handle, away);
    assert_eq!(resting(cx, handle).len(), 2, "`hover` is the head whose tools rest: {:?}", resting(cx, handle));
}
