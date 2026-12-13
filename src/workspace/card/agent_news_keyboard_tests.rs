//! What an agent tells of its own accord (its Thread begins, it is up) is no reason to move the keyboard out of a place that a person went to and that is no pane: the palette that is being
//! typed in, the filter of the Sessions, the Board that is being walked. Each test puts the keyboard in one of those places, lets the program of the pane in front say its news, and reads
//! where the keyboard is. The keyboard that is in a pane (the screen that a Thread begins on, the field of the Thread) still goes to the field of the Thread when it begins: that is the
//! test that the rule keeps no keyboard from the pane that wants it.

use super::scene_tests::{keyboard, press, scene, settle};
use super::*;
use crate::chat::Event;
use gpui_kit::{AnyWindowHandle, FocusHandle, TestAppContext};

/// The pane of the scene: the one in front, the one that has the keyboard.
const PANE: PaneId = 1;

/// The program of the pane says these things, and the window is told that the pane changed, as it is when the program speaks.
fn hear(cx: &mut TestAppContext, workspace: &Entity<Workspace>, events: &[Event]) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&PANE].terminal.clone());
    terminal.update(cx, |terminal, cx| {
        terminal.hears(events, cx);
        cx.notify();
    });
    cx.run_until_parked();
}

/// What the agent says when it is up (`ready`) and when it is starting.
fn hello(ready: bool) -> Vec<Event> {
    vec![Event::Hello { who: "Claude".into(), cwd: format!("/w/{PANE}"), ready, session: None }]
}

/// The handle that has the keyboard, if one does.
fn held(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<FocusHandle> {
    cx.update_window(handle, |_, window, cx| window.focused(cx)).expect("the window is open")
}

/// Whether the palette is open and has the keyboard in its field.
fn palette_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> bool {
    let Some(palette) = cx.update(|cx| workspace.read(cx).palette.clone()) else {
        return false;
    };
    cx.update_window(handle, |_, window, cx| palette.read(cx).focus_handle(cx).is_focused(window)).expect("the window is open")
}

#[gpui_kit::test]
fn a_thread_that_begins_takes_the_keyboard_from_the_screen_of_its_pane(cx: &mut TestAppContext) {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    let at = keyboard(cx, handle, &workspace);
    assert!(at.in_pane, "the keyboard is not in the pane to begin with: {at:?}");
    hear(cx, &workspace, &hello(false));
    settle(cx, handle);
    let at = keyboard(cx, handle, &workspace);
    assert!(cx.update(|cx| workspace.read(cx).panes[&PANE].chat.is_some()), "the pane did not become a Thread");
    assert!(at.in_pane, "the keyboard is not in the field of the Thread that began: {at:?}");
    // And the agent that comes up after leaves it there.
    hear(cx, &workspace, &hello(true));
    settle(cx, handle);
    let at = keyboard(cx, handle, &workspace);
    assert!(at.in_pane, "the keyboard left the field of the Thread when its agent came up: {at:?}");
}

#[gpui_kit::test]
fn an_agent_that_comes_up_leaves_the_keyboard_in_the_palette(cx: &mut TestAppContext) {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    hear(cx, &workspace, &hello(false));
    settle(cx, handle);
    press(cx, handle, "cmd-shift-p");
    assert!(palette_has_the_keyboard(cx, handle, &workspace), "the key does not open the palette with the keyboard in its field: {:?}", keyboard(cx, handle, &workspace));
    hear(cx, &workspace, &hello(true));
    settle(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).palette.is_some()), "the palette went when the agent came up");
    assert!(palette_has_the_keyboard(cx, handle, &workspace), "the agent that came up took the keyboard from the palette: {:?}", keyboard(cx, handle, &workspace));
}

#[gpui_kit::test]
fn a_thread_that_begins_leaves_the_keyboard_in_the_palette(cx: &mut TestAppContext) {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    press(cx, handle, "cmd-shift-p");
    assert!(palette_has_the_keyboard(cx, handle, &workspace), "the key does not open the palette with the keyboard in its field: {:?}", keyboard(cx, handle, &workspace));
    hear(cx, &workspace, &hello(false));
    settle(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).panes[&PANE].chat.is_some()), "the pane did not become a Thread");
    assert!(palette_has_the_keyboard(cx, handle, &workspace), "the Thread that began took the keyboard from the palette: {:?}", keyboard(cx, handle, &workspace));
}

#[gpui_kit::test]
fn an_agent_that_comes_up_leaves_the_keyboard_in_the_filter_of_the_sessions(cx: &mut TestAppContext) {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    hear(cx, &workspace, &hello(false));
    settle(cx, handle);
    press(cx, handle, "cmd-alt-s");
    let in_the_filter = |cx: &mut TestAppContext| {
        let field = cx.update(|cx| workspace.read(cx).files.card.filter_field().cloned());
        field.is_some_and(|field| cx.update_window(handle, |_, window, cx| field.read(cx).focus.is_focused(window)).unwrap_or(false))
    };
    assert!(in_the_filter(cx), "the key does not put the keyboard in the filter of the sessions: {:?}", keyboard(cx, handle, &workspace));
    let before = held(cx, handle);
    hear(cx, &workspace, &hello(true));
    settle(cx, handle);
    assert!(held(cx, handle) == before && in_the_filter(cx), "the agent that came up took the keyboard from the filter of the sessions: {:?}", keyboard(cx, handle, &workspace));
}

#[gpui_kit::test]
fn an_agent_that_comes_up_leaves_the_board_open_with_the_keyboard_in_it(cx: &mut TestAppContext) {
    let _scaled = super::panel_foot_tests::Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    hear(cx, &workspace, &hello(false));
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_overview(window, cx))).expect("the window is open");
    settle(cx, handle);
    let open = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).overview.is_some());
    assert!(open(cx), "the Board did not open");
    let before = held(cx, handle);
    hear(cx, &workspace, &hello(true));
    settle(cx, handle);
    assert!(open(cx), "the agent that came up put the Board away: {:?}", keyboard(cx, handle, &workspace));
    assert!(held(cx, handle) == before, "the agent that came up took the keyboard from the Board: {:?}", keyboard(cx, handle, &workspace));
}
