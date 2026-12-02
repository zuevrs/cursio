//! Focus follows the mouse, in a window (`focus_follows_mouse`: item t4 of `build107_rex_p1a_panes_focus_and_fade`): the pointer moves as it does for a hand,
//! by the real input path (`window.dispatch_event` of a mouse move), over the panes of a tab, and the keyboard is read back from the panes' own focus handles.
//! GPUI's test window; no real agent.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use gpui_kit::test::TestWindowExt as _;

fn open(cx: &mut TestAppContext, follows: bool, panes: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.focus_follows_mouse = follows;
        tab_of(&mut ws, panes, "panes", window, cx);
        ws
    });
    // What a script says with `active yes`: the window is the one in front (a test window is not, unless it is told so, on its own thread).
    crate::notify::pretend_active(Some(true));
    frame(cx, handle);
    give_the_keyboard_to(cx, handle, &view, panes[0]);
    (guard, handle, view)
}

fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn give_the_keyboard_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.tabs[0].focused = pane;
            ws.focus_current(window, cx);
        })
    })
    .expect("the window is open");
    frame(cx, handle);
}

/// The pane that has the keyboard, by its own focus handle (what `sync_focus` reads), or none when it is somewhere else.
fn keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> Option<PaneId> {
    cx.update_window(handle, |_, window, cx| {
        let ws = view.read(cx);
        let mut ids: Vec<PaneId> = ws.panes.keys().copied().collect();
        ids.sort_unstable();
        ids.into_iter().find(|id| ws.panes[id].focus_handle(cx).is_focused(window))
    })
    .expect("the window is open")
}

fn middle_of(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> (f32, f32) {
    let rect = cx.update(|cx| view.read(cx).layout.rect_of(pane)).expect("the pane is drawn");
    (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
}

fn move_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
            cx,
        );
    })
    .expect("the window is open");
    frame(cx, handle);
}

#[gpui_kit::test]
fn a_pointer_that_moves_over_another_pane_gives_it_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[1, 2, 3]);
    assert_eq!(keyboard(cx, handle, &view), Some(1));
    let at = middle_of(cx, &view, 2);
    move_to(cx, handle, at);
    assert_eq!(keyboard(cx, handle, &view), Some(2), "the keyboard is in the pane the pointer is over");
    assert_eq!(cx.update(|cx| view.read(cx).tabs[0].focused), 2, "and the tab knows it");
    // Over the head of a pane too, which is part of the pane.
    let rect = cx.update(|cx| view.read(cx).layout.rect_of(3)).expect("drawn");
    move_to(cx, handle, (rect.x + rect.w / 2.0, rect.y + 6.0));
    assert_eq!(keyboard(cx, handle, &view), Some(3));
}

#[gpui_kit::test]
fn with_the_setting_off_a_pointer_gives_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, false, &[1, 2, 3]);
    let at = middle_of(cx, &view, 3);
    move_to(cx, handle, at);
    assert_eq!(keyboard(cx, handle, &view), Some(1), "no pane listens to the pointer");
}

#[gpui_kit::test]
fn a_pointer_that_crosses_three_panes_fast_leaves_the_keyboard_in_the_last_and_in_one_pane_only(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[1, 2, 3, 4]);
    let spots: Vec<(f32, f32)> = [2, 3, 4].into_iter().map(|pane| middle_of(cx, &view, pane)).collect();
    // The moves come one after the other with no frame between them: the window sees three moves and then draws.
    cx.update_window(handle, |_, window, cx| {
        for (x, y) in &spots {
            let _ = window.dispatch_event(
                gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(*x), gpui_kit::px(*y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
                cx,
            );
        }
    })
    .expect("the window is open");
    frame(cx, handle);
    assert_eq!(keyboard(cx, handle, &view), Some(4));
    assert_eq!(cx.update(|cx| view.read(cx).tabs[0].focused), 4, "the tab agrees with the pane that has the keyboard");
}

#[gpui_kit::test]
fn a_window_that_is_not_in_front_keeps_the_keyboard_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[1, 2]);
    crate::notify::pretend_active(Some(false));
    let at = middle_of(cx, &view, 2);
    move_to(cx, handle, at);
    crate::notify::pretend_active(None);
    assert_eq!(keyboard(cx, handle, &view), Some(1));
}

#[gpui_kit::test]
fn a_keyboard_that_is_in_a_card_beside_the_panes_is_not_taken(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.focus_follows_mouse = true;
        tab_of(&mut ws, &[1, 2], "panes", window, cx);
        ws
    });
    crate::notify::pretend_active(Some(true));
    frame(cx, handle);
    give_the_keyboard_to(cx, handle, &view, 1);
    // Alt-Cmd-C puts the keyboard on the Changes panel at the right of the panes, as a person does to read what changed.
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-alt-c", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(keyboard(cx, handle, &view), None, "the keyboard is in the panel now, not in a pane");
    let at = middle_of(cx, &view, 2);
    move_to(cx, handle, at);
    assert_eq!(keyboard(cx, handle, &view), None, "a pointer going over a pane does not take it from there");
}

#[gpui_kit::test]
fn a_pane_that_asks_the_person_keeps_the_keyboard_until_it_is_answered(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[1, 2]);
    cx.update(|cx| view.update(cx, |ws, cx| {
        ws.queue_view.insert(1, crate::waiting::Standing::Asks("May I run the tests?".to_string()));
        cx.notify();
    }));
    let at = middle_of(cx, &view, 2);
    move_to(cx, handle, at);
    assert_eq!(keyboard(cx, handle, &view), Some(1), "the person is being asked in pane 1");
    cx.update(|cx| view.update(cx, |ws, cx| {
        ws.queue_view.clear();
        cx.notify();
    }));
    let (x, y) = middle_of(cx, &view, 2);
    move_to(cx, handle, (x + 3.0, y + 3.0));
    assert_eq!(keyboard(cx, handle, &view), Some(2), "answered: the pointer takes it again");
}

#[gpui_kit::test]
fn a_pane_that_closes_under_a_pointer_that_stays_does_not_take_the_keyboard_and_a_move_does(cx: &mut TestAppContext) {
    // The pane beside the closed one glides to its room on a spring of the motion clock, and the box it is drawn in reaches the middle of its end place only once it has gone a few points of
    // the way: on the wall clock the pointer that goes there at once is a race that a quick frame loses. The clock is pinned and let go on by hand.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, true, &[1, 2, 3]);
    let rest = middle_of(cx, &view, 1);
    move_to(cx, handle, rest);
    assert_eq!(keyboard(cx, handle, &view), Some(1));
    // Pane 2 closes; the panes move and another one may now be under the pointer, which did not move.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.request_close_pane(2, false, window, cx));
    })
    .expect("the window is open");
    frame(cx, handle);
    frame(cx, handle);
    assert_eq!(keyboard(cx, handle, &view), Some(1), "the pointer did not move: nothing came to it");
    // The glide ends, and the pointer goes to the middle of the place where pane 3 stands then.
    crate::widgets::advance_clock(std::time::Duration::from_millis(1000));
    frame(cx, handle);
    frame(cx, handle);
    let at = middle_of(cx, &view, 3);
    move_to(cx, handle, at);
    assert_eq!(keyboard(cx, handle, &view), Some(3), "a move of the pointer is what counts");
}

#[gpui_kit::test]
fn a_palette_that_is_open_keeps_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true, &[1, 2]);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.toggle_palette(window, cx));
    })
    .expect("the window is open");
    frame(cx, handle);
    let opened = cx.update(|cx| view.read(cx).palette.is_some());
    assert!(opened, "the palette is open");
    let at = middle_of(cx, &view, 2);
    move_to(cx, handle, at);
    assert_eq!(cx.update(|cx| view.read(cx).tabs[0].focused), 1, "the pointer did not carry the keyboard out of the palette");
    assert_eq!(keyboard(cx, handle, &view), None, "it is in the palette's field");
}
