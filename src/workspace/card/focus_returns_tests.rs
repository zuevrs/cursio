//! Where the keyboard goes when what has it is put away or is not drawn any more (`night_focus_returns`). A stop of the Tab key or a field
//! that is no longer in the frame still has the keyboard as far as GPUI goes, and a key pressed then is heard by nothing, shortcuts too:
//! "I pressed Cmd-B and now typing does nothing". The path of the keyboard through the window (`context_stack`) is empty then; it is
//! what these tests read, as the scripts of `night_focus_returns` do.
//!
//! - A panel beside the panes that is closed by its key, its button or the palette, or that a window made too narrow does not draw
//!   (`fit_docks`), while the keyboard is in it: the pane in front has the keyboard (`panels_keep_keyboard`).
//! - Find, Find next and Find previous with a Thread in front, whoever asks (the palette's row, the key with the keyboard on a panel): the
//!   bar of the Thread opens with the keyboard in it, and not the bar of the terminal behind it, which is not drawn.

use super::panel_foot_tests::Scaled;
use super::scene_tests::{keyboard, press, scene, settle};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The names of what the keyboard's path holds, as the keymap sees them: empty when the keyboard is on a handle that is not in the frame.
fn path_of(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    cx.update_window(handle, |_, window, _| window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" "))
        .expect("the window is open")
}

/// What `body` does to the workspace, in the window, and the window drawn after it.
fn do_in_window(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, body: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| body(ws, window, cx))).expect("the window is open");
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_keyboard_is_in_the_pane_when_the_panel_at_the_right_that_has_it_is_put_away(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    do_in_window(cx, handle, &workspace, Workspace::focus_files_panel);
    let at = keyboard(cx, handle, &workspace);
    assert!(at.stop.as_deref().is_some_and(|stop| stop.starts_with("files")), "the keyboard is not on a stop of the files panel: {at:?}");
    // Cmd-B, the button and the palette's row are the one toggle.
    do_in_window(cx, handle, &workspace, |ws, window, cx| ws.toggle_files(window, cx));
    assert!(!workspace.read_with(cx, |ws, _| ws.files.open), "the files panel is still open");
    let at = keyboard(cx, handle, &workspace);
    assert!(at.in_pane, "the keyboard is not in the pane after the files panel was put away: {at:?}; path [{}]", path_of(cx, handle));
    assert!(!path_of(cx, handle).is_empty(), "the keyboard is on a handle that is not in the frame after the files panel was put away");
}

#[gpui_kit::test]
fn the_keyboard_is_in_the_pane_when_the_panel_at_the_right_is_not_drawn_in_a_window_made_narrow(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    // The files at the right have the keyboard: the window is made too narrow for the panes and for them (no panel at the left stands beside the panes since his A1089a),
    // and they give way (`fit_docks`).
    do_in_window(cx, handle, &workspace, Workspace::focus_files_panel);
    let at = keyboard(cx, handle, &workspace);
    assert!(at.stop.as_deref().is_some_and(|stop| stop.starts_with("files")), "the keyboard is not on a stop of the files panel: {at:?}");
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(500.0), gpui_kit::px(600.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    let drawn = cx.update_window(handle, |_, window, cx| workspace.read(cx).dock_drawn(window)).expect("the window is open");
    assert!(workspace.read_with(cx, |ws, _| ws.files.open) && !drawn, "the panel at the right is not the one that the window has no room for");
    let at = keyboard(cx, handle, &workspace);
    assert!(at.in_pane, "the keyboard is not in the pane after the window took the panel away: {at:?}; path [{}]", path_of(cx, handle));
    assert!(!path_of(cx, handle).is_empty(), "the keyboard is on a handle that is not in the frame");
}

#[gpui_kit::test]
fn the_keyboard_is_in_the_pane_when_the_sessions_panel_that_has_it_is_put_away(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    press(cx, handle, "cmd-alt-s");
    let at = keyboard(cx, handle, &workspace);
    let in_the_filter = cx.update(|cx| workspace.read(cx).files.card.filter_field().cloned()).is_some_and(|field| cx.update_window(handle, |_, window, cx| field.read(cx).focus.is_focused(window)).unwrap_or(false));
    assert!(in_the_filter, "the keyboard is not in the filter of the sessions: {at:?}");
    do_in_window(cx, handle, &workspace, |ws, window, cx| ws.toggle_sessions(window, cx));
    let at = keyboard(cx, handle, &workspace);
    assert!(at.in_pane, "the keyboard is not in the pane after the sessions panel was put away: {at:?}; path [{}]", path_of(cx, handle));
    assert!(!path_of(cx, handle).is_empty(), "the keyboard is on a handle that is not in the frame");
}

#[gpui_kit::test]
fn a_stop_of_the_tabs_or_the_heads_keeps_the_keyboard_when_a_panel_is_not_drawn(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    // No panel at the right is open, and one stop of the chrome has the keyboard: it is not a panel's, so it is left where it is.
    let held = cx.update(|cx| workspace.read(cx).card_stop_handle("tab-0", cx));
    cx.update_window(handle, |_, window, cx| window.focus(&held, cx)).expect("the window is open");
    settle(cx, handle);
    let kept = cx.update_window(handle, |_, window, _| held.is_focused(window)).expect("the window is open");
    assert!(kept, "the keyboard was taken from a stop of the chrome by a panel that is not drawn");
}

/// What a program that began a conversation would have told: pane 1 is a Thread once it has heard it, and it has said something to find.
fn conversation() -> Vec<crate::chat::Event> {
    use crate::chat::{Event, How};
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: "/tmp/panel-foot-test".into(), ready: true, session: Some("focus-returns-1".into()) },
        Event::User { text: "show me the code".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Here it is, the code.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn find_with_a_thread_in_front_opens_the_bar_of_the_thread_and_the_keyboard_is_in_it(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&conversation(), cx));
    });
    cx.run_until_parked();
    do_in_window(cx, handle, &workspace, |ws, window, cx| ws.focus_current(window, cx));
    assert!(workspace.read_with(cx, |ws, _| ws.panes[&1].shows_chat()), "pane 1 is a Thread");
    assert!(path_of(cx, handle).contains("Composer"), "the keyboard is in the field of the Thread: {}", path_of(cx, handle));
    // What the palette's rows and the keys of the window ask for: the key with the keyboard in the field is the Thread's own.
    let ways: [(&str, Command); 3] = [("Find", Command::Find), ("Find next", Command::FindNext), ("Find previous", Command::FindPrevious)];
    for (way, command) in ways {
        do_in_window(cx, handle, &workspace, move |ws, window, cx| ws.run_command(command, window, cx));
        let path = path_of(cx, handle);
        assert!(path.contains("Chat") && path.contains("Field"), "{way}: the keyboard is not in the bar of the Thread: [{path}]");
        // Escape shuts the bar and the keyboard is back in the field to write in.
        press(cx, handle, "escape");
        let path = path_of(cx, handle);
        assert!(path.contains("Composer"), "{way}: Escape did not bring the keyboard back to the field: [{path}]");
    }
}
