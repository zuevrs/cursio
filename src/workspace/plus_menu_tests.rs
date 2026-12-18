//! The menu of a plain press on a `+`: what can be made new, the Thread first, then the Terminal, then an assistant. The way back for a closed tab stays behind a right press
//! (`plus_door_tests`). A window test: the press goes through the real input path, and the lines are read by the names that scripts know them by.

use super::plus_door_tests::{right_press, top_of, two_tabs};
use super::popover_kit::{click, drawn};
use crate::config::{NewTabOpens, TabsLayout};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_plain_press_on_the_plus_opens_the_thread_first_then_the_terminal_and_an_assistant(cx: &mut TestAppContext) {
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, workspace) = two_tabs(cx, layout, NewTabOpens::Thread);
        click(cx, handle, "", "new-tab");
        assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "plus-menu")), "a plain press opens the menu of the plus ({layout:?})");
        assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), 2, "the press itself makes no tab ({layout:?})");
        assert_eq!(drawn(cx, handle, "plus-menu"), ["plus-menu", "plus-menu-assistant", "plus-menu-terminal", "plus-menu-thread"], "the three things that can be made ({layout:?})");
        assert!(top_of("plus-menu-thread") < top_of("plus-menu-terminal"), "the Thread is first ({layout:?})");
        assert!(top_of("plus-menu-terminal") < top_of("plus-menu-assistant"), "an assistant is the last of the three ({layout:?})");
    }
}

#[gpui_kit::test]
fn the_kind_that_a_new_tab_opens_does_not_change_the_order_of_the_lines(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = two_tabs(cx, TabsLayout::Vertical, NewTabOpens::Terminal);
    click(cx, handle, "", "new-tab");
    drawn(cx, handle, "plus-menu");
    assert!(top_of("plus-menu-thread") < top_of("plus-menu-terminal"), "the Thread stays first where a new tab is a Terminal");
}

#[gpui_kit::test]
fn the_terminal_line_opens_a_tab_and_the_menu_goes(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    click(cx, handle, "", "new-tab");
    click(cx, handle, "plus-menu", "plus-menu-terminal");
    cx.run_until_parked();
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), 3, "the line opens a tab");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "and the menu is gone");
}

#[gpui_kit::test]
fn the_assistant_line_opens_the_sheet_where_the_press_was_and_makes_no_tab(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Vertical, NewTabOpens::Thread);
    click(cx, handle, "", "new-tab");
    let plus = crate::probe::centre("new-tab").expect("the plus is drawn");
    click(cx, handle, "plus-menu", "plus-menu-assistant");
    cx.run_until_parked();
    let anchor = workspace.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| sheet.anchor));
    let Some(Some(anchor)) = anchor else { panic!("the sheet is open and knows the press that asked for it: {anchor:?}") };
    assert!((f32::from(anchor.x) - plus.0).abs() < 2.0 && (f32::from(anchor.y) - plus.1).abs() < 2.0, "the press was on the plus: {anchor:?} against {plus:?}");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), 2, "no tab is made by opening the sheet");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "the menu is gone");
}

#[gpui_kit::test]
fn a_right_press_is_still_the_list_of_closed_tabs_and_has_no_plain_menu_beside_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    right_press(cx, handle, "new-tab");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "closed-menu")), "the right press opens the list of the closed tabs");
    assert!(drawn(cx, handle, "plus-menu").is_empty(), "and none of the plain menu stands beside it");
}

#[gpui_kit::test]
fn a_window_of_another_computer_offers_no_assistant(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("studio".to_string())));
    click(cx, handle, "", "new-tab");
    assert_eq!(drawn(cx, handle, "plus-menu"), ["plus-menu", "plus-menu-terminal", "plus-menu-thread"], "assistants are this Mac's: there is no line for one");
}
