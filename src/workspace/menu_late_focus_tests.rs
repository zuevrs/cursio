//! A menu that a person opened just after a new page keeps the keyboard when the Thread of that page comes up under it, so that the next Escape closes the menu (b4091). The Thread of a
//! new tab is up some seconds after the tab itself (its agent has to start), and the window gave the keyboard to the pane at that moment, out of the menu that was open: the Escape went to
//! the pane and the menu stayed until a second press. The windows are GPUI's test platform and the panes are stand-ins: no agent runs, the program of the pane is told by hand.

use super::chrome_window_tests::{a_thread, hear, scene};
use super::door_tests::tab_of;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Two frames, and the work that they ask for.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The path of the keyboard through the window, as the keymap sees it.
fn path_of(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    cx.update_window(handle, |_, window, _| window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" ")).expect("the window is open")
}

/// The bar's menu is opened as the press of `...` does, and Escape is pressed: whether the menu is gone.
fn escape_closes_the_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).expect("the window is open");
    draw(cx, handle);
    workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_none())
}

fn open_the_bars_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_more_menu(gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(40.0)), window, cx))).expect("the window is open");
    draw(cx, handle);
    assert!(workspace.read_with(cx, |ws, _| ws.sidebar.menu.is_some()), "the bar's menu is open");
}

#[gpui_kit::test]
fn a_menu_opened_one_frame_after_a_new_tab_is_closed_by_the_next_escape_though_the_thread_of_the_page_comes_up_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 900.0, &[1], None, None);
    // Where nothing comes up under it, Escape closes the menu: what the claim below is held against.
    open_the_bars_menu(cx, handle, &workspace);
    assert!(path_of(cx, handle).contains("PopupMenu"), "the keyboard is in the menu that was just opened");
    assert!(escape_closes_the_menu(cx, handle, &workspace), "Escape closes the menu where nothing comes up under it");
    // A new tab; one frame after it the menu is opened; then the Thread of the new page comes up.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            tab_of(ws, &[2], "new", window, cx);
            ws.select_tab_at(1, window, cx);
        })
    })
    .expect("the window is open");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    open_the_bars_menu(cx, handle, &workspace);
    hear(cx, handle, &workspace, 2, &a_thread(2, "It is in `src/main.rs`."));
    assert!(workspace.read_with(cx, |ws, _| ws.panes[&2].chat.is_some()), "the Thread of the new page is up");
    assert!(path_of(cx, handle).contains("PopupMenu"), "the keyboard stays in the menu that is open when the Thread comes up under it: [{}]", path_of(cx, handle));
    assert!(escape_closes_the_menu(cx, handle, &workspace), "the next Escape closes the menu");
}
