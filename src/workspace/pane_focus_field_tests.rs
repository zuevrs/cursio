//! A press into a field that a Thread draws besides its line to write in (the bar of its find, the box that edits a message, the place that
//! answers a helper, the card that asks) makes that pane the one the keyboard is in. `Workspace::sync_focus` notes the pane that GPUI has the
//! keyboard in, and those fields have focus handles of their own, which the Thread's line to write in does not contain: before this, `describe`
//! starred the pane beside, Command-W asked to close the agent that the person had not pressed, and a script's `chat` read the wrong Thread. The
//! window is GPUI's test platform; the press goes through the real input path.
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What the agent says of a session that is ready: a first question and its answer, so that the Thread has a list to find in.
fn a_thread(pane: PaneId) -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("field-{pane}")) },
        crate::chat::Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        crate::chat::Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The window is drawn twice and the tasks it started are let run: the frame is where the window notes the pane that has the keyboard.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The pane that the tab in front says has the keyboard.
fn focused(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The keyboard is given to the pane by the window's own way in (the head, a key), which notes the pane as it does so.
fn give_the_keyboard_to(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_pane(pane, window, cx))).expect("the window is open");
    frames(cx, handle);
}

#[gpui_kit::test]
fn a_press_into_the_find_field_of_the_thread_beside_makes_that_pane_the_one_that_has_the_keyboard_and_a_field_that_has_it_not_does_not(cx: &mut TestAppContext) {
    // Two panes of 750 points side by side: the first, a shell, has the keyboard; the second is a Thread with an answer to find in.
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91, 92], "fields", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1500.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&92].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_thread(92), cx));
    });
    frames(cx, handle);
    assert_eq!(focused(cx, &workspace), 91, "the first pane has the keyboard to begin with");

    // The bar of the find of the Thread beside is open, and the keyboard is in the first pane: a field that has not the keyboard is no reason to
    // move the window's idea of it. The bar is opened as the key opens it and the keyboard is given back to the first pane the way the head gives it.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let chat = ws.panes[&92].chat.clone().expect("the second pane shows a Thread");
            chat.update(cx, |chat, cx| chat.open_find(window, cx));
        })
    })
    .expect("the window is open");
    give_the_keyboard_to(cx, handle, &workspace, 91);
    let in_the_bar = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| workspace.read(cx).panes[&92].chat.as_ref().is_some_and(|chat| chat.read(cx).find_has_keyboard(window, cx)))
            .expect("the window is open")
    };
    assert!(!in_the_bar(cx), "the keyboard is in the first pane, not in the bar that stays open beside it");
    assert_eq!(focused(cx, &workspace), 91, "an open bar that has not the keyboard leaves the first pane the one that has it");

    // A press into the field of that bar, as the mouse makes it: GPUI has the keyboard in the field, and the pane that draws it is the one that has it.
    click(cx, handle, "chat-find-", "chat-find-input");
    frames(cx, handle);
    assert!(in_the_bar(cx), "the press put the keyboard in the field of the bar");
    assert_eq!(focused(cx, &workspace), 92, "the tab's focused pane is the Thread whose field has the keyboard");

    // And the keyboard goes back by the window's own way: the first pane is the one again, the bar still open.
    give_the_keyboard_to(cx, handle, &workspace, 91);
    assert!(!in_the_bar(cx));
    assert_eq!(focused(cx, &workspace), 91, "the keyboard is in the first pane again");
}
