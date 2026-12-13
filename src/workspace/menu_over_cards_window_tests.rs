//! The menus of the window and its palette are painted over the cards that a Thread docks over its field (`layers::Layer::Menu`). The card of what the agent left running is laid in
//! the window's deferred layer at the default priority, and a menu that was laid in the tree's own order is painted before every deferred layer: the list stood over the middle lines of
//! the pane's menu and over the last rows of the palette, and took the presses that were meant for them. The test reads the ORDER that the window paints in (`probe::painted_over`),
//! never a point: where the lines stand is not what was wrong. The windows are GPUI's test platform.

use super::popover_kit::arrived;
use super::proc_thread_window_tests::{THREAD, a_thread_that_runs, the_agent_with_a_build, the_build_left};
use super::*;
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A Thread whose agent left a build running, with the list of it that the chip opens over the Thread's field, and the frame that draws it.
fn a_thread_with_a_tray(cx: &mut TestAppContext) -> (probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = a_thread_that_runs(cx, the_agent_with_a_build());
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Running { items: vec![the_build_left()] }], cx));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    super::popover_kit::open_chip(cx, handle, "chat-foot-chip-running", "chat-tray");
    (guard, handle, workspace)
}

/// Whether `name` was painted over the tray in the one frame that is drawn now: none where either was not painted in it.
fn over_the_tray(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> Option<bool> {
    probe::start_counting_places();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(probe::drawn_of("chat-foot-card").is_some(), "the list of what runs is drawn over the Thread's field");
    probe::painted_over(name, "chat-foot-card")
}

#[gpui_kit::test]
fn the_menu_of_a_head_is_painted_over_the_tray_of_the_thread_and_so_takes_the_presses_on_its_lines(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_thread_with_a_tray(cx);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_head_menu(THREAD, gpui_kit::point(gpui_kit::px(200.0), gpui_kit::px(40.0)), window, cx)))
        .expect("the window is open");
    arrived(cx, handle, "pane-menu");
    assert_eq!(over_the_tray(cx, handle, "pane-menu"), Some(true), "the menu is painted after the tray, so it lies over it and its lines under the tray are the menu's");
}

#[gpui_kit::test]
fn the_palette_is_painted_over_the_tray_of_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_thread_with_a_tray(cx);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_palette(window, cx))).expect("the window is open");
    arrived(cx, handle, "palette-list");
    assert_eq!(over_the_tray(cx, handle, "palette-list"), Some(true), "the palette is painted after the tray, so its last rows are not under it");
}
