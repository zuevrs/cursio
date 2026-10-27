//! The menus that the window keeps while they are open, when the scheme changes (b329). Each row of a menu is made with a copy of the colours of
//! the scheme it was opened in (the 18 `PopupMenu::build` sites hold `theme` by value), so a window that follows the system from light to dark
//! with a menu open drew the old scheme's rows over the new scheme's panes. `Workspace::set_scheme` puts the menus away now (`put_menus_away`),
//! as a click away does, and only when a colour changes: the same scheme dressed again (the glass switched) leaves them open.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::theme::schemes;
use gpui_kit::{AnyWindowHandle, TestAppContext, point, px};

fn scene(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1, 2], "main", window, cx);
        ws.active = 0;
        ws
    })
}

/// The window goes to the other family's own scheme, as it does when the system changes or a person picks one.
fn other_scheme(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let other = if ws.theme.appearance == Appearance::Dark { Appearance::Light } else { Appearance::Dark };
            ws.set_scheme(schemes::default_for(other), window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The scheme that is in use, dressed again: nothing changes in it.
fn same_scheme(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let scheme = schemes::find(ws.theme.scheme).expect("the scheme in use is one of the sixteen");
            ws.set_scheme(scheme, window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_menu_of_a_pane_that_is_open_is_put_away_when_the_scheme_changes_and_not_when_it_is_only_dressed_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_pane_menu(1, point(px(220.0), px(180.0)), window, cx))).unwrap();
    assert!(cx.update(|cx| view.read(cx).pane_menu.is_some()), "the menu of the pane is open");
    same_scheme(cx, handle, &view);
    assert!(cx.update(|cx| view.read(cx).pane_menu.is_some()), "the same colours put nothing away");
    other_scheme(cx, handle, &view);
    assert!(cx.update(|cx| view.read(cx).pane_menu.is_none()), "the menu made in the old scheme is gone");
}

#[gpui_kit::test]
fn the_menu_of_a_tab_and_the_head_menu_of_a_pane_are_put_away_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let tab = ws.tabs[0].id;
            ws.open_tab_menu(tab, point(px(120.0), px(50.0)), window, cx);
        })
    })
    .unwrap();
    assert!(cx.update(|cx| view.read(cx).sidebar.menu.is_some()), "the menu of the tab is open");
    other_scheme(cx, handle, &view);
    assert!(cx.update(|cx| view.read(cx).sidebar.menu.is_none()), "the menu of the tab is gone");

    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_head_menu(2, point(px(300.0), px(60.0)), window, cx))).unwrap();
    assert!(cx.update(|cx| view.read(cx).pane_menu.is_some()), "the whole menu of a pane is open");
    other_scheme(cx, handle, &view);
    assert!(cx.update(|cx| view.read(cx).pane_menu.is_none()), "and is put away as the short one is");
    // The window keeps working: a menu opens again, in the new scheme.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_pane_menu(1, point(px(220.0), px(180.0)), window, cx))).unwrap();
    assert!(cx.update(|cx| view.read(cx).pane_menu.is_some()), "a menu can be opened again");
}
