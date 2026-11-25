//! Window tests for `fix9_tab_menu_card`: a tab's hover `FactsCard` (`tab-card`) and other row/header tooltips
//! never coexist with an open context menu (`tab-menu`, `mark_menu`, `session-menu`, `pane-menu`, `files-menu`),
//! whether the menu is opened after the hover card is visible, before the 500ms hover timer fires, or from the keyboard.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::TabsLayout;
use crate::probe;
use crate::sessions;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Point, Pixels, TestAppContext, point, px};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

pub(super) fn center_of(name: &str) -> Point<Pixels> {
    let (x, y) = probe::centre(name).unwrap_or_else(|| panic!("missing control {name:?}; seen:\n{}", probe::all()));
    point(px(x), px(y))
}

pub(super) fn render_frame(handle: gpui_kit::AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
}

pub(super) fn move_to(handle: gpui_kit::AnyWindowHandle, at: Point<Pixels>, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(gpui_kit::PlatformInput::MouseMove(MouseMoveEvent {
            position: at,
            pressed_button: None,
            modifiers: Modifiers::default(),
        }), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

fn right_click(handle: gpui_kit::AnyWindowHandle, at: Point<Pixels>, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(gpui_kit::PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Right,
            position: at,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        }), cx);
        let _ = window.dispatch_event(gpui_kit::PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Right,
            position: at,
            modifiers: Modifiers::default(),
            click_count: 1,
        }), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

fn press_escape(handle: gpui_kit::AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(gpui_kit::PlatformInput::KeyDown(KeyDownEvent {
            keystroke: Keystroke::parse("escape").unwrap(),
            is_held: false,
            prefer_character_input: false,
        }), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn vertical_tab_menu_dismisses_hover_card_in_the_same_frame_and_cancels_pending_hover_timer(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        tab_of(&mut ws, &[11], "alpha-tab", window, cx);
        tab_of(&mut ws, &[12], "beta-tab", window, cx);
        for id in [11, 12] {
            ws.panes[&id].terminal.update(cx, |terminal, _| {
                terminal.process = Some("claude".to_string());
                terminal.ports = vec![3000];
            });
        }
        ws
    });
    render_frame(handle, cx);
    crate::widgets::advance_clock(Duration::from_millis(600));
    render_frame(handle, cx);

    // 1. Hover side-tab-0 past the 500ms delay so tab-card-0 is visible.
    let tab0 = center_of("side-tab-0");
    move_to(handle, tab0, cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(probe::drawn_of("tab-card-0").is_some(), "hovering side-tab-0 should show tab-card-0");
    assert!(probe::drawn_of("tab-card").is_some(), "hovering side-tab-0 should show tab-card");
    assert!(probe::drawn_of("tab-menu-rename").is_none());

    // 2. Right-click side-tab-0 while tab-card-0 is visible: the menu opens and tab-card-0 disappears in the SAME frame.
    right_click(handle, tab0, cx);
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_some()), "sidebar menu should be open");
    assert!(probe::drawn_of("tab-menu-rename").is_some(), "tab-menu-rename should be drawn");
    assert!(probe::drawn_of("tab-card-0").is_none(), "tab-card-0 must be gone in the very frame the menu opens");
    assert!(probe::drawn_of("tab-card").is_none(), "tab-card must be gone in the very frame the menu opens");

    // 3. Even after another 600ms with the pointer still on side-tab-0, the card stays gone while the menu is open.
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(probe::drawn_of("tab-menu-rename").is_some());
    assert!(probe::drawn_of("tab-card-0").is_none(), "tab-card-0 must stay gone while tab-menu is open");

    // 4. Close the menu with Escape without moving the pointer: the card does NOT pop back up on its own.
    press_escape(handle, cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()));
    assert!(probe::drawn_of("tab-menu-rename").is_none());
    assert!(probe::drawn_of("tab-card-0").is_none(), "tab-card-0 must not pop back up after Escape without moving the pointer");

    // 5. Moving the pointer onto side-tab-1 and resting 600ms shows tab-card-1 normally.
    let tab1 = center_of("side-tab-1");
    move_to(handle, tab1, cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(probe::drawn_of("tab-card-1").is_some(), "moving onto side-tab-1 and resting should show tab-card-1");

    // 6. Opening the context menu programmatically (`open_tab_menu`, as `ContextMenu` / `Shift-F10` does) also dismisses tab-card-1 in the same frame.
    cx.update_window(handle, |_, window, cx| {
        let id = workspace.read(cx).tabs[1].id;
        workspace.update(cx, |ws, cx| ws.open_tab_menu(id, tab1, window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    assert!(probe::drawn_of("tab-menu-rename").is_some());
    assert!(probe::drawn_of("tab-card-1").is_none(), "keyboard-opened tab menu must dismiss tab-card-1 in the same frame");
    press_escape(handle, cx);

    // 7. Right-clicking side-tab-0 BEFORE the 500ms hover timer fires cancels the timer so the card never appears over the menu.
    let tab0 = center_of("side-tab-0");
    move_to(handle, tab0, cx);
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(probe::drawn_of("tab-card-0").is_none(), "at 100ms the hover card is not visible yet");

    right_click(handle, tab0, cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(probe::drawn_of("tab-menu-rename").is_some());
    assert!(probe::drawn_of("tab-card-0").is_none(), "pending 500ms hover timer must not fire over an open tab menu");
}

#[gpui_kit::test]
fn horizontal_tab_menu_and_mark_menu_dismiss_hover_card_in_the_same_frame(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Horizontal;
        tab_of(&mut ws, &[21, 22], "horiz-one", window, cx);
        tab_of(&mut ws, &[23], "horiz-two", window, cx);
        for id in [21, 23] {
            ws.panes[&id].terminal.update(cx, |terminal, _| {
                terminal.process = Some("claude".to_string());
                terminal.ports = vec![3000];
            });
        }
        ws
    });
    render_frame(handle, cx);

    // 1. Hover tab-0 in the top bar past 500ms -> tab-card-0 appears.
    let tab0 = center_of("tab-0");
    move_to(handle, tab0, cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(probe::drawn_of("tab-card-0").is_some(), "hovering tab-0 should show tab-card-0");

    // 2. Right-click tab-0 -> tab-menu opens and tab-card-0 is gone in the same frame.
    right_click(handle, tab0, cx);
    assert!(probe::drawn_of("tab-menu-rename").is_some());
    assert!(probe::drawn_of("tab-card-0").is_none(), "tab-card-0 must be gone in the frame tab-menu opens");
    press_escape(handle, cx);

    // 3. Hover tab-1 past 500ms -> tab-card-1 appears.
    let tab1 = center_of("tab-1");
    move_to(handle, tab1, cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(probe::drawn_of("tab-card-1").is_some(), "moving to tab-1 and resting should show tab-card-1");

    // 4. Right-click tab-disc-0-0 to open the mark menu -> mark_menu opens and no tab-card or tooltip can appear over it.
    let disc = center_of("tab-disc-0-0");
    move_to(handle, disc, cx);
    right_click(handle, disc, cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(workspace.read_with(cx, |ws, _| ws.mark_menu.is_some()), "mark_menu should be open");
    assert!(probe::drawn_of("mark-name").is_some());
    assert!(probe::drawn_of("tab-card").is_none(), "tab-card must not appear over mark_menu");
    assert!(probe::drawn_of("tooltip").is_none(), "disc tooltip must not appear over mark_menu");
}

#[gpui_kit::test]
fn session_and_pane_menus_dismiss_hover_tips(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        tab_of(&mut ws, &[31, 32], "work", window, cx);
        ws.panes[&31].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        let root = PathBuf::from("/tmp/project");
        ws.files.following = ws.current_directory(cx);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.ask_for_the_sessions();
        ws.files.card.set_test_earlier(
            root.clone(),
            vec![sessions::Past {
                product: sessions::Product::Claude,
                id: "sess-menu-card-1".into(),
                title: "Fix hover card over context menu".into(),
                cwd: root,
                at: SystemTime::now() - Duration::from_secs(120),
                file: None,
                named: false,
                archived: false,
            }],
        );
        ws
    });
    render_frame(handle, cx);
    crate::widgets::advance_clock(Duration::from_millis(600));
    render_frame(handle, cx);

    // 1. Hover session-earlier-0 past 500ms -> tooltip appears.
    let row0 = center_of("session-earlier-0");
    move_to(handle, row0, cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(probe::drawn_of("tooltip").is_some(), "hovering session-earlier-0 should show its tooltip");

    // 2. Right-click session-earlier-0 -> session menu opens and tooltip disappears in the same frame.
    right_click(handle, row0, cx);
    assert!(workspace.read_with(cx, |ws, _| ws.files.card.has_menu()), "session menu should be open");
    assert!(probe::drawn_of("session-menu-rename").is_some());
    assert!(probe::drawn_of("tooltip").is_none(), "session row tooltip must be gone when session-menu opens");
    press_escape(handle, cx);
    // The card of the sessions is a layer over the panes (`sessions_door.rs`) and they have no tips under it: it is put away before the pane's own are looked at.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.hide_sessions(window, cx))).unwrap();
    render_frame(handle, cx);

    // 3. Hover pane-close-31 past 500ms -> tooltip appears, then right-click pane-close-31 -> pane-menu opens and tooltip disappears.
    let close_btn = center_of("pane-close-31");
    move_to(handle, close_btn, cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(probe::drawn_of("tooltip").is_some(), "hovering pane-close-31 should show its tooltip");

    right_click(handle, close_btn, cx);
    assert!(workspace.read_with(cx, |ws, _| ws.pane_menu.is_some()), "pane menu should be open");
    assert!(probe::drawn_of("pane-menu-paste").is_some());
    assert!(probe::drawn_of("tooltip").is_none(), "pane header tooltip must be gone when pane-menu opens");
}
