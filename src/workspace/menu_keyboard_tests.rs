//! A menu that goes gives the keyboard back to a control that is still drawn (fix145, the window monkey, seed 2092).
//!
//! A context menu remembers where the keyboard was before it opened (`remember_menu_return_focus`) and gives it back when it goes
//! (`restore_menu_return_focus`). A key of the window does not close the menu: ⌥⌘T opens another tab while the bar's menu is open, and the pane
//! that held the keyboard is then no longer drawn. A handle that no element holds is no keyboard at all, so the menu that went afterwards (here:
//! the colours changed, which puts every menu away) left the window with no key context and every shortcut dead until a click, the same
//! fault as `changes_keyboard_tests`. The keyboard now goes to the pane in front where the control it came from is not drawn any more.

use super::*;
use crate::theme::Appearance;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// Two frames, and the work that they ask for. The window is not told that it is in front, so the net under the keyboard (`keys_kept.rs`)
/// does not act: these tests read what the place that gives the keyboard back did, which is what they are for.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A window with the real keys bound and two tabs: `panes` panes in a row in the first (in front, the keyboard in its first pane), one in the second.
fn tabs(cx: &mut TestAppContext, panes: &[PaneId]) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, panes, "one", window, cx);
        tab_of(&mut ws, &[9], "two", window, cx);
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    draw(cx, handle);
    (guard, handle, view)
}

/// What `body` does to the workspace, in its window.
fn in_window<T>(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, body: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> T) -> T {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| body(ws, window, cx))).expect("the window is open")
}

/// The path of the keyboard through the window, as the keymap sees it: empty where the keyboard is on a handle that is not in the frame.
fn path_of(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    cx.update_window(handle, |_, window, _| window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" "))
        .expect("the window is open")
}

/// The bar's menu opens over what is in front, with the keyboard in it, as `ctl bar-more` does.
fn open_bars_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    in_window(cx, handle, view, |ws, window, cx| ws.open_more_menu(gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(40.0)), window, cx));
    draw(cx, handle);
    assert!(view.read_with(cx, |ws, _| ws.sidebar.menu.is_some()), "the bar's menu is open");
    assert!(path_of(cx, handle).contains("PopupMenu"), "and the keyboard is in it");
}

#[gpui_kit::test]
fn a_menu_put_away_after_the_tab_under_it_was_left_gives_the_keyboard_to_the_pane_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tabs(cx, &[1]);
    open_bars_menu(cx, handle, &view);
    // A key opens another tab while the menu stays open: the first tab's pane, where the keyboard was before the menu, is not drawn any more.
    in_window(cx, handle, &view, |ws, window, cx| ws.select_tab_at(1, window, cx));
    draw(cx, handle);
    assert!(view.read_with(cx, |ws, _| ws.sidebar.menu.is_some()), "the menu is still open: no key closes it but its own");
    // ⇧⌘L: the colours change and every menu is put away, which gives the keyboard back.
    cx.update_window(handle, |_, window, cx| window.press("cmd-shift-l", cx)).expect("the window is open");
    draw(cx, handle);
    let (light, closed) = view.read_with(cx, |ws, _| (ws.theme.appearance == Appearance::Light, ws.sidebar.menu.is_none()));
    assert!(light, "the key was heard and changed the colours");
    assert!(closed, "and the menu went with the change");
    let path = path_of(cx, handle);
    assert!(path.contains("Workspace"), "the window has no key context after the menu went, and every shortcut is dead until a click: path [{path}]");
}

#[gpui_kit::test]
fn a_menu_put_away_by_a_click_away_after_the_tab_under_it_was_left_does_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tabs(cx, &[1]);
    open_bars_menu(cx, handle, &view);
    in_window(cx, handle, &view, |ws, window, cx| ws.select_tab_at(1, window, cx));
    draw(cx, handle);
    // A click outside, or Escape, is the menu's own way out (`render_tab_menu`'s `away`, the popup's `DismissEvent`).
    in_window(cx, handle, &view, |ws, window, cx| ws.close_tab_menu(window, cx));
    draw(cx, handle);
    let path = path_of(cx, handle);
    assert!(path.contains("Workspace"), "path [{path}]");
    let in_front = cx
        .update_window(handle, |_, window, cx| view.read(cx).panes.get(&9).is_some_and(|pane| pane.focus_handle(cx).is_focused(window)))
        .expect("the window is open");
    assert!(in_front, "the keyboard is in the pane of the tab in front");
}

#[gpui_kit::test]
fn a_menu_that_goes_gives_the_keyboard_back_to_the_control_it_came_from_where_that_is_still_drawn(cx: &mut TestAppContext) {
    // Two panes side by side in the first tab, the keyboard in the SECOND one when the menu opens, and `focus_current` (the pane that the tab
    // says is its own) is the first: only the remembered handle can put the keyboard in the second.
    let (_guard, handle, view) = tabs(cx, &[1, 2]);
    cx.update_window(handle, |_, window, cx| {
        let second = view.read(cx).panes.get(&2).expect("the second pane").focus_handle(cx);
        window.focus(&second, cx);
    })
    .expect("the window is open");
    in_window(cx, handle, &view, |ws, window, cx| ws.open_more_menu(gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(40.0)), window, cx));
    draw(cx, handle);
    in_window(cx, handle, &view, |ws, window, cx| ws.close_tab_menu(window, cx));
    let (second_has_it, first_has_it) = cx
        .update_window(handle, |_, window, cx| {
            let ws = view.read(cx);
            (ws.panes[&2].focus_handle(cx).is_focused(window), ws.panes[&1].focus_handle(cx).is_focused(window))
        })
        .expect("the window is open");
    assert!(second_has_it && !first_has_it, "the keyboard goes back to the pane it came from, not to the one the tab calls its own");
}
