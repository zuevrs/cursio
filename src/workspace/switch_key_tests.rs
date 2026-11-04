//! The key of the head's switch between a Thread and the agent's own screen, in a window (`build133` t5). The button can be hidden now (the calm set hides it),
//! so the key is the door that a person has with a hidden button: `⌃⌘T` does what the button does for the pane that has the keyboard, with the button drawn or
//! hidden, and does nothing, and says nothing, in a pane whose agent has no other form and in a window with no tab. The panes are stand-ins (a closed session,
//! nothing is spawned: `switch_back_tests`), so what is read is what the pane was told to start.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_back_tests::{command_of, focused, scene, terminal_command, thread_command, with};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The key, through the keys of the app, in the window of `scene`, as a person with the keyboard in the pane presses it.
fn press_the_key(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update(|cx| crate::app::bind_keys(cx));
    with(cx, handle, workspace, |ws, window, cx| ws.focus_current(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes(handle, "ctrl-cmd-t");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_key_puts_a_thread_in_its_own_screen_at_its_session_as_the_button_does(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 60, Form::Chat, "key-thread", false);
    press_the_key(cx, handle, &workspace);
    let opening = focused(cx, &workspace);
    assert_ne!(opening, 60, "the key switches: the pane is replaced by the form that opens");
    cx.update(|cx| assert_eq!(command_of(workspace.read(cx), opening, cx), terminal_command("key-thread")));
}

#[gpui_kit::test]
fn the_key_puts_an_agents_own_screen_in_a_thread_at_its_session(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 61, Form::Terminal, "key-terminal", false);
    press_the_key(cx, handle, &workspace);
    let opening = focused(cx, &workspace);
    assert_ne!(opening, 61);
    cx.update(|cx| assert_eq!(command_of(workspace.read(cx), opening, cx), thread_command("key-terminal")));
}

#[gpui_kit::test]
fn the_key_works_with_the_button_hidden_which_is_what_it_is_for(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 63, Form::Chat, "key-hidden", false);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.pane_buttons_hidden = Some(vec!["pane-switch".to_string()]);
            cx.notify();
        })
    });
    press_the_key(cx, handle, &workspace);
    let opening = focused(cx, &workspace);
    assert_ne!(opening, 63, "the key does not need the button");
    cx.update(|cx| assert_eq!(command_of(workspace.read(cx), opening, cx), terminal_command("key-hidden")));
}

#[gpui_kit::test]
fn the_key_does_nothing_in_a_pane_that_is_a_plain_shell(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[62], "work", window, cx);
        ws.active = 0;
        ws
    });
    press_the_key(cx, handle, &workspace);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!((ws.tabs[0].focused, ws.panes.len()), (62, 1), "a shell has no other form: nothing opens, nothing is replaced");
        assert!(ws.panes[&62].note.is_none(), "and nothing is said");
    });
}

#[gpui_kit::test]
fn the_key_does_nothing_in_a_window_with_no_tab_and_does_not_panic(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| quiet_workspace(window, cx));
    assert!(cx.update(|cx| workspace.read(cx).tabs.is_empty()), "the window has no tab");
    with(cx, handle, &workspace, |ws, window, cx| ws.switch_form_focused(window, cx));
    cx.update(|cx| assert!(workspace.read(cx).tabs.is_empty() && workspace.read(cx).panes.is_empty()));
}
