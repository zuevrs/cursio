//! The list of the vertical tabs that hides until it is needed (`tabs_hide`, build124), in a window of GPUI's test platform. This file starts with what
//! the setting is to the window and the palette (t2): the two commands that say it, when each is offered, and that each writes the one key and nothing
//! else. What the window does with the list while it is hidden (t3, t4) follows.

use super::door_tests::{quiet_workspace, tab_of};
use super::*;
use crate::config::{TabsHide, TabsLayout};
use crate::palette::Choice;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with two tabs, the tabs in the strip or in the list as `layout` says and the hiding as `hide` says.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, hide: TabsHide) -> Scene {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = layout;
                ws.config.tabs_hide = hide;
                for n in 0..2u32 {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    let scene = (guard, handle, view);
    settle(cx);
    scene
}

/// Time passes for what eases in (the column that comes or goes), and what was asked away from the window comes back.
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// What the window asks of its shell from now on: the settings that came out of it.
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<Pick>>> {
    let picks: Rc<RefCell<Vec<Pick>>> = Rc::default();
    let log = picks.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) | WorkspaceEvent::RailPick(pick) = event {
                log.borrow_mut().push(pick.clone());
            }
        })
        .detach();
    });
    picks
}

/// Whether the palette of the window lists the command now.
fn offered(cx: &mut TestAppContext, workspace: &Entity<Workspace>, command: Command) -> bool {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(command)))
}

/// The config is told a layout, or a hiding, as `apply_config` is when the shell has saved the pick.
fn set_config(cx: &mut TestAppContext, workspace: &Entity<Workspace>, layout: TabsLayout, hide: TabsHide) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { tabs: layout, tabs_hide: hide, ..ws.config.clone() };
            ws.apply_config(&config, cx);
        });
    });
    settle(cx);
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(command, window, cx));
    })
    .expect("the window is open");
    settle(cx);
}

#[gpui_kit::test]
fn each_command_is_offered_where_it_has_something_to_do(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never);
    let (hide, always) = (Command::HideTabListUntilNeeded, Command::AlwaysShowTabList);
    assert!(offered(cx, &workspace, hide) && !offered(cx, &workspace, always), "the list is always shown: the one thing to say is that it hides");
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Auto);
    assert!(!offered(cx, &workspace, hide) && offered(cx, &workspace, always), "the list hides: the one thing to say is that it stays");
    // With the tabs along the top there is no list: hiding it is not offered, and turning the hiding off (a key the file still has) is.
    set_config(cx, &workspace, TabsLayout::Horizontal, TabsHide::Never);
    assert!(!offered(cx, &workspace, hide), "there is no list to hide along the top");
    assert!(!offered(cx, &workspace, always), "and nothing that is hidden to show");
    set_config(cx, &workspace, TabsLayout::Horizontal, TabsHide::Auto);
    assert!(offered(cx, &workspace, always), "a file that says auto can be put back from the palette, whichever way the tabs are");
}

#[gpui_kit::test]
fn each_command_writes_the_one_key_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 860.0, TabsLayout::Vertical, TabsHide::Never);
    let picks = listen(cx, &workspace);
    run(cx, handle, &workspace, Command::HideTabListUntilNeeded);
    assert_eq!(*picks.borrow(), [Pick::TabsHide(TabsHide::Auto)], "one word for the file, and the layout of the tabs is not touched");
    picks.borrow_mut().clear();
    run(cx, handle, &workspace, Command::AlwaysShowTabList);
    assert_eq!(*picks.borrow(), [Pick::TabsHide(TabsHide::Never)]);
}

#[gpui_kit::test]
fn the_setting_does_nothing_to_a_window_that_has_its_tabs_along_the_top(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, 860.0, TabsLayout::Horizontal, TabsHide::Auto);
    assert_eq!(cx.update(|cx| workspace.read(cx).side_width(860.0)), 0.0, "there was no column");
}
