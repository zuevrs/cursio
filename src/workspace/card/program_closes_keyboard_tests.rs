//! A pane that ends of its own accord (the shell in it is over, the server says it is gone) is no reason to move the keyboard out of a place that a person went to and that is no pane: the
//! palette that is being typed in, the filter of the Sessions. Where the pane that ends had the keyboard, it still goes to the pane that is left, as it does when a person closes it.
//! Each test puts the keyboard in a place, ends the pane 2 (alone in a tab behind the first) and reads where the keyboard is.

use super::keyboard_kit::{held, in_the_filter, palette_has_the_keyboard, two_tabs};
use super::scene_tests::{keyboard, press, settle};
use super::*;
use crate::session::News;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// How the pane 2 ends without anybody closing it.
#[derive(Clone, Copy, Debug)]
enum End {
    /// The shell in it says that it is over, with no fault.
    Exits,
    /// The server says that the pane is gone.
    Gone,
}

/// The pane 2 ends as `how` says, and the window is let to draw.
fn ends(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, how: End) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| match how {
            End::Exits => ws.pane_exited(2, 0, window, cx),
            End::Gone => ws.on_news(News::Gone(2), window, cx),
        })
    })
    .expect("the window is open");
    settle(cx, handle);
    assert!(!cx.update(|cx| workspace.read(cx).panes.contains_key(&2)), "the pane did not end ({how:?})");
}

fn the_palette_keeps_the_keyboard(cx: &mut TestAppContext, how: End) {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = two_tabs(cx);
    press(cx, handle, "cmd-shift-p");
    assert!(palette_has_the_keyboard(cx, handle, &workspace), "the key does not open the palette with the keyboard in its field: {:?}", keyboard(cx, handle, &workspace));
    ends(cx, handle, &workspace, how);
    assert!(cx.update(|cx| workspace.read(cx).palette.is_some()), "the palette went when the pane ended ({how:?})");
    assert!(palette_has_the_keyboard(cx, handle, &workspace), "the pane that ended took the keyboard from the palette ({how:?}): {:?}", keyboard(cx, handle, &workspace));
}

#[gpui_kit::test]
fn a_shell_that_exits_in_another_tab_leaves_the_keyboard_in_the_palette(cx: &mut TestAppContext) {
    the_palette_keeps_the_keyboard(cx, End::Exits);
}

#[gpui_kit::test]
fn a_pane_that_the_server_lets_go_leaves_the_keyboard_in_the_palette(cx: &mut TestAppContext) {
    the_palette_keeps_the_keyboard(cx, End::Gone);
}

#[gpui_kit::test]
fn a_shell_that_exits_in_another_tab_leaves_the_keyboard_in_the_filter_of_the_sessions(cx: &mut TestAppContext) {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = two_tabs(cx);
    press(cx, handle, "cmd-alt-s");
    assert!(in_the_filter(cx, handle, &workspace), "the key does not put the keyboard in the filter of the sessions: {:?}", keyboard(cx, handle, &workspace));
    let before = held(cx, handle);
    ends(cx, handle, &workspace, End::Exits);
    assert!(held(cx, handle) == before && in_the_filter(cx, handle, &workspace), "the pane that ended took the keyboard from the filter of the sessions: {:?}", keyboard(cx, handle, &workspace));
}

#[gpui_kit::test]
fn a_shell_that_exits_with_the_keyboard_in_it_gives_the_keyboard_to_the_pane_that_is_left(cx: &mut TestAppContext) {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = two_tabs(cx);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.select_tab_at(1, window, cx))).expect("the window is open");
    settle(cx, handle);
    let at = keyboard(cx, handle, &workspace);
    let in_front = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs.get(ws.active).map(|tab| tab.focused)
    });
    assert!(at.in_pane && in_front == Some(2), "the keyboard is not in the pane 2 to begin with: {at:?}, the tab in front has {in_front:?}");
    ends(cx, handle, &workspace, End::Exits);
    let at = keyboard(cx, handle, &workspace);
    assert!(at.in_pane, "the keyboard did not go to the pane that is left when the pane that had it ended: {at:?}");
}
