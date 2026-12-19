//! The two presses on a `+`: a plain press is New Tab, what its key does (the page of tiles where a new tab is a Thread), in the strip, at the foot of the side list and in the bar of a
//! window with no tab; a right press is the menu with the closed tabs, which holds the line that makes an assistant (`plus_door_tests`). A window test: the press goes through the real
//! input path, and the lines are read by the names that scripts know them by.

use super::plus_door_tests::{right_press, two_tabs};
use super::popover_kit::click;
use crate::config::{NewTabOpens, TabsLayout};
use crate::palette::Command;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// What the pane in front of the window is, as far as a new tab can tell: whether it shows a Thread and whether it is a page nobody has answered.
fn front_kind(cx: &mut TestAppContext, workspace: &Entity<super::Workspace>) -> (bool, bool) {
    workspace.read_with(cx, |ws, _| {
        let pane = ws.tabs[ws.active].focused;
        let held = ws.panes.get(&pane).expect("the pane in front");
        (held.chat.is_some(), held.page)
    })
}

fn tabs_of(cx: &mut TestAppContext, workspace: &Entity<super::Workspace>) -> usize {
    workspace.read_with(cx, |ws, _| ws.tabs.len())
}

fn no_menu(cx: &mut TestAppContext, workspace: &Entity<super::Workspace>) -> bool {
    workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none())
}

fn new_tab_by_the_command(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<super::Workspace>) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::NewTab, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_plain_press_on_the_plus_opens_what_the_new_tab_command_opens_and_no_menu(cx: &mut TestAppContext) {
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        for opens in [NewTabOpens::Thread, NewTabOpens::Terminal] {
            let (_guard, handle, workspace) = two_tabs(cx, layout, opens);
            click(cx, handle, "", "new-tab");
            cx.run_until_parked();
            assert_eq!(tabs_of(cx, &workspace), 3, "the press made a tab ({layout:?}, {opens:?})");
            assert!(no_menu(cx, &workspace), "and opened no menu ({layout:?}, {opens:?})");
            let by_the_press = front_kind(cx, &workspace);
            new_tab_by_the_command(cx, handle, &workspace);
            assert_eq!(tabs_of(cx, &workspace), 4, "the command makes one as well ({layout:?}, {opens:?})");
            assert_eq!(by_the_press, front_kind(cx, &workspace), "of the same kind: the plus and the command come to the same door ({layout:?}, {opens:?})");
        }
    }
}

#[gpui_kit::test]
fn the_assistant_line_of_the_right_press_opens_the_sheet_over_the_plus_and_makes_no_tab(cx: &mut TestAppContext) {
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, workspace) = two_tabs(cx, layout, NewTabOpens::Thread);
        right_press(cx, handle, "new-tab");
        assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "closed-menu")), "the right press opens the menu of the plus ({layout:?})");
        let plus = crate::probe::centre("new-tab").expect("the plus is drawn");
        click(cx, handle, "closed-menu", "closed-menu-assistant");
        cx.run_until_parked();
        let anchor = workspace.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| sheet.anchor));
        let Some(Some(anchor)) = anchor else { panic!("the sheet is open and knows the press that asked for it ({layout:?}): {anchor:?}") };
        assert!((f32::from(anchor.x) - plus.0).abs() < 2.0 && (f32::from(anchor.y) - plus.1).abs() < 2.0, "the press was on the plus ({layout:?}): {anchor:?} against {plus:?}");
        assert_eq!(tabs_of(cx, &workspace), 2, "no tab is made by opening the sheet ({layout:?})");
        assert!(no_menu(cx, &workspace), "and the menu is gone ({layout:?})");
    }
}
