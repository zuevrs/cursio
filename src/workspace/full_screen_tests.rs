//! `Enter full screen` (`Exit full screen` while the window fills the screen): the command that takes the window to full screen and back (`palette::Command::ToggleFullScreen`). It is a row of the
//! palette and a line of the View menu, each says what a press does NOW, and each door does what it says. Nothing else in the window took the window there: a Mac has the green button, a window of
//! Windows had no door at all. The window is GPUI's test platform; the pane is a stand-in, as in the other window tests of the workspace.
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::palette::{Choice, Command};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, OwnedMenuItem, TestAppContext};

/// The words of the palette's row for the command as the palette lists it now; none where it is not listed.
fn row_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::ToggleFullScreen)).map(|entry| entry.title))
}

/// The words and the action of the View menu's line for the command, as the window installed the menus; none where the menu has no such line.
fn line_of(cx: &mut TestAppContext) -> Option<(String, Box<dyn Action>)> {
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let view = menus.into_iter().find(|menu| menu.name.as_ref() == "View")?;
    view.items.into_iter().find_map(|item| match item {
        OwnedMenuItem::Action { name, action, .. } if action.partial_eq(&ToggleFullScreen) => Some((name, action)),
        _ => None,
    })
}

fn menu_words(cx: &mut TestAppContext) -> Option<String> {
    line_of(cx).map(|(words, _)| words)
}

/// A frame of the window, which is what notes whether it fills the screen, and the menu that follows.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn fills_the_screen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    cx.update_window(handle, |_, window, _| window.is_fullscreen()).unwrap()
}

#[gpui_kit::test]
fn the_palette_and_the_view_menu_take_the_window_to_full_screen_and_back_and_each_says_what_a_press_does(cx: &mut TestAppContext) {
    // One tab of one stand-in pane: the window with a tab has the handler of the menu's line in its own root (the window with none leaves it to the shell, `empty_window_keys_tests`).
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    cx.update(crate::app::set_menus);
    frame(cx, handle);
    // In a window: both doors offer to go in, and there is one row and one line for it.
    assert_eq!(row_of(cx, &workspace).as_deref(), Some("Enter full screen"), "a row of the palette");
    assert_eq!(menu_words(cx).as_deref(), Some("Enter Full Screen"), "a line of the View menu");
    assert!(!fills_the_screen(cx, handle));
    // The palette's door.
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ToggleFullScreen, window, cx))).unwrap();
    frame(cx, handle);
    assert!(fills_the_screen(cx, handle), "the row took the window to full screen");
    assert_eq!(row_of(cx, &workspace).as_deref(), Some("Exit full screen"), "the row now offers the way out");
    assert_eq!(menu_words(cx).as_deref(), Some("Exit Full Screen"), "and so does the line");
    // The menu's door: the action of its line, sent to the window, takes the window back. A window that a person uses has the keyboard in a pane, and the line is sent to what has the
    // keyboard (as in `header_split_tests`): with the keyboard nowhere, the line met no handler of the workspace here and the window stayed as it was.
    cx.update_window(handle, |_, window, cx| {
        let focus = workspace.read(cx).panes[&1].view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .unwrap();
    frame(cx, handle);
    let (_, action) = line_of(cx).expect("the line of the menu");
    cx.update_window(handle, |_, window, cx| window.dispatch_action(action, cx)).unwrap();
    frame(cx, handle);
    assert!(!fills_the_screen(cx, handle), "the line took the window out of full screen");
    assert_eq!(row_of(cx, &workspace).as_deref(), Some("Enter full screen"));
    assert_eq!(menu_words(cx).as_deref(), Some("Enter Full Screen"));
}
