//! The door of the `+` button (`build129`, t1, b680): a right press on it opens the list of the tabs that were closed lately, the other kind of
//! new tab at its foot (the Thread and Terminal pair of `thread_first`), and `Customize view` under a hairline, as the menu of a tab ends
//! with it. A window test: the press goes through the real input path, and the lines are read by the names that scripts know them by.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{drawn, window};
use super::*;
use crate::config::{NewTabOpens, TabsLayout};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, point, px};

/// A right press on the middle of the control of this name, as the mouse makes it, and the frame that has what it opened.
pub(super) fn right_press(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, name: &str) {
    drawn(cx, handle, name);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = point(px(x), px(y));
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Right, position, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }),
            cx,
        );
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Right, position, modifiers: Modifiers::default(), click_count: 1 }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A workspace of two tabs, the tabs along the top or at the side, with `opens` as what a new tab is.
pub(super) fn two_tabs(
    cx: &mut TestAppContext,
    layout: TabsLayout,
    opens: NewTabOpens,
) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, gpui_kit::Entity<Workspace>) {
    let made = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        ws.config.new_tab = Some(opens);
        tab_of(&mut ws, &[11], "alpha", window, cx);
        tab_of(&mut ws, &[12], "beta", window, cx);
        ws
    });
    let (_, handle, _) = &made;
    cx.update_window(*handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    made
}

/// Where a line of the menu stands from the top of the window, so that the order of the lines can be read.
pub(super) fn top_of(name: &str) -> f32 {
    crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn; what is:\n{}", crate::probe::all())).1
}

#[gpui_kit::test]
fn the_plus_in_the_strip_opens_the_closed_tabs_the_other_kind_of_tab_and_customize_view(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    right_press(cx, handle, "new-tab");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "closed-menu")), "the right press opens the menu of the plus");
    let lines = drawn(cx, handle, "closed-menu");
    // The line that makes an assistant is new in this menu: it stands where the other places to start something stand, and nowhere before the person asks for it.
    assert_eq!(
        lines,
        ["closed-menu", "closed-menu-assistant", "closed-menu-customize", "closed-menu-join", "closed-menu-none", "closed-menu-terminal"],
        "nothing was closed, the Terminal is the other kind, New assistant and Join a session follow it, and the view is the foot"
    );
    assert!(top_of("closed-menu-none") < top_of("closed-menu-terminal"), "the closed tabs stay first");
    assert!(top_of("closed-menu-terminal") < top_of("closed-menu-assistant"), "New assistant stands under the other kind of tab");
    assert!(top_of("closed-menu-assistant") < top_of("closed-menu-join"), "and over Join a session");
    assert!(top_of("closed-menu-join") < top_of("closed-menu-customize"), "Customize view is the foot, under Join a session");
}

#[gpui_kit::test]
fn where_a_new_tab_is_a_terminal_the_other_kind_is_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Terminal);
    right_press(cx, handle, "new-tab");
    assert_eq!(drawn(cx, handle, "closed-menu"), ["closed-menu", "closed-menu-assistant", "closed-menu-customize", "closed-menu-join", "closed-menu-none", "closed-menu-thread"]);
}

#[gpui_kit::test]
fn the_plus_at_the_foot_of_the_side_list_has_the_same_lines(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Vertical, NewTabOpens::Thread);
    right_press(cx, handle, "new-tab");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "closed-menu")));
    assert_eq!(drawn(cx, handle, "closed-menu"), ["closed-menu", "closed-menu-assistant", "closed-menu-customize", "closed-menu-join", "closed-menu-none", "closed-menu-terminal"]);
}

#[gpui_kit::test]
fn the_line_opens_customize_view_in_place_of_the_menu_of_the_plus(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    right_press(cx, handle, "new-tab");
    super::popover_kit::click(cx, handle, "closed-menu", "closed-menu-customize");
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "customize-menu")), "Customize view is what is open now");
    let seen = drawn(cx, handle, "customize-");
    assert!(seen.iter().any(|name| name == "customize-color-scheme"), "its first list is drawn; what is: {seen:?}");
    assert!(drawn(cx, handle, "closed-menu").is_empty(), "the menu of the plus is gone");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), 2, "no tab was opened by the press");
}

#[gpui_kit::test]
fn the_other_kind_of_tab_still_opens_what_it_says(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    right_press(cx, handle, "new-tab");
    super::popover_kit::click(cx, handle, "closed-menu", "closed-menu-terminal");
    cx.run_until_parked();
    assert_eq!(workspace.read_with(cx, |ws, _| ws.tabs.len()), 3, "the line opens a tab");
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "and the menu is gone");
}
