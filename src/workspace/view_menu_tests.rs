//! The View menu's submenus of choices in a window (b3181): a frame tells the menu which way is in force, whatever door changed it (here the file's words, as the shell
//! hands them to the window), and a line of a submenu, sent to the window as the menu sends it, asks the same door that Customize View and Settings ask: the shell is asked
//! to save the choice, or the scheme and the style are kept as the picker keeps them. The window is GPUI's test platform with a stand-in pane, as in the other window tests of the
//! workspace; the lines are found by the actions they carry and not by their words.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::sidebar_hide_tests::{listen, settle};
use super::*;
use crate::config::{Config, InterfaceStyle, PaneStyle, TabsLayout, TabsPlace, TabsSide};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, OwnedMenuItem, TestAppContext};

/// A window of one tab with a stand-in pane that has the keyboard (a line of the menu is sent to what has it), and the menus installed as the app builds them.
fn opened(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    cx.update(crate::app::set_menus);
    cx.update_window(handle, |_, window, cx| {
        let focus = workspace.read(cx).panes[&1].view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .unwrap();
    frame(cx, handle);
    (guard, handle, workspace)
}

/// A frame of the window, which is what tells the menu, and the menu that follows (the call is deferred to after the frame).
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The lines of the submenu whose first line carries `first`: each line's action and whether it is ticked, as the window installed the menus.
fn lines_of(cx: &mut TestAppContext, first: &dyn Action) -> Vec<(Box<dyn Action>, bool)> {
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let view = menus.into_iter().find(|menu| menu.name.as_ref() == "View").expect("the View menu");
    let sub = view
        .items
        .into_iter()
        .find_map(|item| match item {
            OwnedMenuItem::Submenu(menu) if matches!(menu.items.first(), Some(OwnedMenuItem::Action { action, .. }) if action.partial_eq(first)) => Some(menu),
            _ => None,
        })
        .expect("the View menu has the submenu of that choice");
    sub.items
        .into_iter()
        .filter_map(|item| match item {
            OwnedMenuItem::Action { action, checked, .. } => Some((action, checked)),
            _ => None,
        })
        .collect()
}

/// Which line of the submenu is ticked, as its place among the lines; none when no line is.
fn ticked(lines: &[(Box<dyn Action>, bool)]) -> Vec<usize> {
    lines.iter().enumerate().filter(|(_, (_, on))| *on).map(|(at, _)| at).collect()
}

/// A line of a menu sent to the window as the menu sends it: the action goes to what has the keyboard.
fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl Action) {
    cx.update_window(handle, |_, window, cx| window.dispatch_action(Box::new(action), cx)).unwrap();
    settle(cx);
}

/// What the shell tells the window when the file says other things: its words are read again and the window takes them up.
fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, change: impl FnOnce(&mut Config)) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let mut config = ws.config.clone();
            change(&mut config);
            ws.apply_config(&config, cx);
        })
    });
}

#[gpui_kit::test]
fn a_frame_tells_the_menu_where_the_tabs_stand_and_the_style_of_the_pane_heads_and_the_ticks_follow_the_file(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = opened(cx);
    let place_now = workspace.read_with(cx, |ws, _| TabsPlace::of(&ws.config));
    let places = [TabsPlace::Top, TabsPlace::Bottom, TabsPlace::Left, TabsPlace::Right];
    let tabs = lines_of(cx, &PlaceTabs(TabsPlace::Top));
    assert_eq!(ticked(&tabs), [places.iter().position(|place| *place == place_now).unwrap()], "the tick is where the tabs stand now");
    // The file moves the tabs to the list at the right edge and makes the heads compact: a frame later, the menu has the ticks there.
    tell(cx, &workspace, |config| {
        config.tabs = TabsLayout::Vertical;
        config.tabs_side = TabsSide::Right;
        config.pane_style = PaneStyle::Compact;
    });
    frame(cx, handle);
    assert_eq!(ticked(&lines_of(cx, &PlaceTabs(TabsPlace::Top))), [3], "Right");
    assert_eq!(ticked(&lines_of(cx, &StylePanes(PaneStyle::Comfortable))), [1], "Compact");
    tell(cx, &workspace, |config| {
        config.tabs = TabsLayout::Horizontal;
        config.strip_at = crate::config::StripAt::Bottom;
        config.pane_style = PaneStyle::Comfortable;
    });
    frame(cx, handle);
    assert_eq!(ticked(&lines_of(cx, &PlaceTabs(TabsPlace::Top))), [1], "Bottom");
    assert_eq!(ticked(&lines_of(cx, &StylePanes(PaneStyle::Comfortable))), [0], "Comfortable");
}

#[gpui_kit::test]
fn a_line_of_a_submenu_asks_the_door_that_customize_view_and_settings_ask(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = opened(cx);
    let picks = listen(cx, &workspace);
    send(cx, handle, PlaceTabs(TabsPlace::Left));
    assert_eq!(*picks.borrow(), [Pick::TabsPlace(TabsPlace::Left)], "the tabs go to the list at the left, as the row of Settings says it");
    picks.borrow_mut().clear();
    send(cx, handle, StylePanes(PaneStyle::Compact));
    assert_eq!(*picks.borrow(), [Pick::PaneStyle(PaneStyle::Compact)]);
    picks.borrow_mut().clear();
    send(cx, handle, StyleInterface(InterfaceStyle::Classic));
    assert_eq!(*picks.borrow(), [Pick::InterfaceStyle(InterfaceStyle::Classic)], "worn at once and kept, as `keep_style` does it");
    picks.borrow_mut().clear();
    let scheme = crate::theme::schemes::all()[1].id;
    send(cx, handle, PickScheme(scheme.to_string()));
    assert_eq!(*picks.borrow(), [Pick::Theme(crate::config::ThemeChoice::from_word(scheme))], "the scheme is kept as the picker keeps it");
    picks.borrow_mut().clear();
    // A scheme that the picker does not list is no line to act on: nothing is asked.
    send(cx, handle, PickScheme("a-scheme-nobody-has".to_string()));
    assert!(picks.borrow().is_empty());
}
