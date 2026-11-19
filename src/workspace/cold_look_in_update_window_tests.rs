//! The window puts a note into a Thread, or switches it to another agent, from inside its own update (`git_note`, `pick_agent`), and the Thread syncs itself then. A Thread that looked at the
//! question before a cold resume from that sync asked the window for the switch (`ask_before_cold_resume`), the window was being updated, and GPUI ended the whole app ("cannot read
//! Workspace while it is already being updated": nine scripts of the e2e suite on the tip of 2026-11-19, `thread_first_next_gui`, `walks_gui`, `chat_msgs_gui` and the rest). Only a frame asks the
//! window now (`ChatView::cold_look`); a sync has what the frames last told.
//!
//! Nothing here starts an agent: the window and its Thread are the scene of `across_window_tests`.

use super::across_window_tests::after_a_turn;
use super::limit_continue_window_tests::{settle, thread_now};
use super::*;
use crate::chat::How;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_note_that_the_window_puts_into_a_claude_thread_from_inside_its_own_update_does_not_ask_the_window_and_the_next_frame_does(cx: &mut TestAppContext) {
    let scene = after_a_turn(cx, "cold-look-update", How::Fine, "Arithmetic");
    let pane = thread_now(cx, &scene).0;
    let before = cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread").items.len());
    // As `git_note` does it: the window is leased while the Thread is told, and the Thread syncs itself on the note.
    cx.update_window(scene.handle, |_, _, cx| {
        scene.ws.update(cx, |ws, cx| {
            let chat = ws.panes[&pane].chat.clone().expect("the pane shows a Thread");
            chat.update(cx, |chat, cx| chat.put_note("A note from the window", false, cx));
        })
    })
    .expect("the window is open");
    settle(cx, scene.handle);
    let after = cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread").items.len());
    assert!(after > before, "the note is a row of the Thread ({before} rows before, {after} after), and the app is still here to say so");
    // The same from the very window update that switches the agent: the pane goes on with Codex and says it in a note.
    let went_on = super::across_window_tests::go_on_with(cx, &scene, "Codex");
    assert_eq!(went_on, pane, "the Thread goes on in its own pane");
}
