//! The cross at the end of the Sessions panel's head (his A1028: «открыл еще сесси в сайдбаре. удобно было бы там кнопку закрыть их вместо иконки треда нового»): the head's one button puts the PANEL away
//! (`toggle_sessions`, as the bar's Sessions button does), it stands where the plus of a new Thread stood, and the plus is gone. A window in one row has no bar, so the same cross is
//! pinned there with the other tests of that row (`one_row_tests.rs`). The windows are GPUI's test platform, a Mac's.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots, window};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with the strip of tabs on top and the Sessions panel open at the left, with no session in its list (so the panel says its own line for a new Thread).
fn open_panel(cx: &mut TestAppContext, width: f32) -> Scene {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Horizontal;
        ws.found.clear();
        tab_of(&mut ws, &[91, 92], "calm", window, cx);
        ws.focus_current(window, cx);
        ws.files.following = ws.current_directory(cx);
        let root = std::path::PathBuf::from("/work/close-it");
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.files.sessions.open = true;
        ws.files.card.set_test_earlier(root, Vec::new());
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
    (guard, handle, workspace)
}

/// Time passes for what eases in or out, and what was asked away from the window comes back.
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// The head of the panel ends in the cross, level with the project's chip and to its right, with no plus beside it; a press on it puts the panel away (the flag that the bar's button turns is off,
/// the head is no longer drawn and the panels' words say it is shut). The empty panel keeps its own line for a new Thread: that door of the panel is not the head's.
#[gpui_kit::test]
fn the_head_ends_in_the_cross_with_no_plus_and_a_press_on_it_puts_the_panel_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_panel(cx, 1100.0);
    let seen = spots(cx, handle, "session");
    let names: Vec<&String> = seen.keys().collect();
    assert!(!seen.contains_key("session-new"), "the head has no plus that opens a new Thread: {names:?}");
    let close = *seen.get("sessions-close").unwrap_or_else(|| panic!("the head draws the cross that puts the panel away: {names:?}"));
    let project = *seen.get("sessions-project").unwrap_or_else(|| panic!("the head draws the project: {names:?}"));
    let middle = |one: [f32; 4]| one[1] + one[3] / 2.0;
    assert!((middle(project) - middle(close)).abs() < 0.5, "the cross is level with the project: {project:?} {close:?}");
    assert!(close[0] >= project[0] + project[2], "and at the end of the row, to the right of the project: {project:?} {close:?}");
    assert!(seen.contains_key("sessions-new-thread"), "the panel that has no session keeps its own line for a new Thread: {names:?}");
    assert!(workspace.read_with(cx, |ws, _| ws.files.sessions.open), "the panel is open");

    click(cx, handle, "session", "sessions-close");
    settle(cx);
    assert!(!workspace.read_with(cx, |ws, _| ws.files.sessions.open), "a press on the cross puts the panel away, as the bar's button does");
    let gone = spots(cx, handle, "session");
    assert!(!gone.contains_key("sessions-close") && !gone.contains_key("sessions-project"), "and its head is not drawn: {:?}", gone.keys().collect::<Vec<_>>());
    let panels = workspace.read_with(cx, |ws, _| ws.describe_panels());
    assert!(panels.contains("sessions closed"), "{panels}");
}

/// The words and the keys that the cross's tooltip says are in the code of the head, which the window's test platform cannot read (a tooltip's words are not a control): `Hide Sessions` with the
/// keys of the command `focus-sessions`, as the bar's button says them (`sessions_clock_window_tests`), and what the plus had is not there any more.
#[test]
fn the_tooltip_of_the_cross_says_hide_sessions_with_the_keys_of_the_command_as_the_bars_button_does() {
    let source = include_str!("files_view.rs");
    let start = source.find("pub(super) fn render_sessions").expect("the Sessions panel has a head");
    let body = &source[start..];
    let body = &body[..body.find("\n    }\n").expect("the end of the function")];
    assert!(body.contains("\"sessions-close\"") && body.contains("assets::CLOSE") && body.contains("this.toggle_sessions(window, cx)"), "{body}");
    assert!(body.contains("tr!(\"Hide Sessions\")") && body.contains("tip_keys(\"focus-sessions\", \"\\u{2325}\\u{2318}S\")"), "{body}");
    assert!(!body.contains("session-new") && !body.contains("assets::PLUS") && !body.contains("toggle_palette"), "the plus and its way to a new Thread are gone from the head: {body}");
}
