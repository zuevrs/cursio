//! The messages that wait in the queue of a Thread when it goes on with another agent. The queue is the old session's own and the new agent's session knows none of it. A turn that
//! failed holds the messages said behind it (they wait, paused, for a Send now or a Take it back), and the agent is then no longer at work, so the Thread can be switched: what was
//! sent must not be lost with the old pane. It comes back in the field of the Thread that takes its place, a paragraph for each, with its files, as a stop gives it back
//! (`dropped_queue`; `Workspace::replace_for_agent_switch`). The panes are stand-ins and no agent runs: the Thread is told what a session would tell it.

use super::limit_continue_window_tests::{PANE, Scene, THREE, at_its_limit, no_accounts, settle, thread_now};
use super::*;
use crate::chat::{Event, Item};
use gpui_kit::TestAppContext;

/// Two messages that wait behind the turn that ended, the second with a file.
pub(super) fn two_wait(cx: &mut TestAppContext, scene: &Scene, file: &std::path::Path) {
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::User { text: "run them again".into(), queued: true, files: Vec::new() },
                    Event::User { text: "and read the notes".into(), queued: true, files: vec![file.to_string_lossy().into_owned()] },
                ],
                cx,
            )
        });
    });
    settle(cx, scene.handle);
}

/// The id that the catalogue gives the agent called `name`.
fn id_of(cx: &mut TestAppContext, scene: &Scene, name: &str) -> String {
    cx.update(|cx| {
        let merged = crate::catalogue::merged(&scene.ws.read(cx).config);
        merged.entries.iter().find(|entry| entry.name == name).map(|entry| entry.id.clone()).unwrap_or_else(|| panic!("{name} is in the catalogue"))
    })
}

/// The agent is chosen in the list of the Thread, and the switch is made (its brief is made away from the window, and the pane is given the new agent when it is there).
fn choose(cx: &mut TestAppContext, scene: &Scene, agent: &str) {
    choose_in(cx, scene, PANE, agent);
}

/// The same for the Thread in `pane`: a Thread that has been switched once stands in the pane that the switch gave it, not in the one it began in.
pub(super) fn choose_in(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, agent: &str) {
    let id = id_of(cx, scene, agent);
    cx.update_window(scene.handle, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.pick_agent(pane, &id, false, window, cx))).unwrap();
    settle(cx, scene.handle);
    settle(cx, scene.handle);
}

/// What the Thread in the focused pane of the window has in its field, and which files go along with the next message.
pub(super) fn field_and_files(cx: &mut TestAppContext, scene: &Scene) -> (String, Vec<std::path::PathBuf>) {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let chat = ws.panes[&ws.tabs[0].focused].chat.clone().expect("the pane shows a Thread");
        let (words, _, files, _, _, _) = chat.read(cx).carry_over(cx);
        (words, files)
    })
}

/// How many messages wait in the Thread of the focused pane.
pub(super) fn waiting_now(cx: &mut TestAppContext, scene: &Scene) -> usize {
    thread_now(cx, scene).1.iter().filter(|item| matches!(item, Item::User { queued: true, .. })).count()
}

#[gpui_kit::test]
fn messages_that_waited_behind_a_turn_that_ended_are_in_the_field_with_their_files_when_the_thread_goes_on_with_another_agent(cx: &mut TestAppContext) {
    let _store = no_accounts("switch-waiting");
    let scene = at_its_limit(cx, "switch-waiting", "Claude Code", &THREE, false, true);
    let notes = scene._home.write("project/notes.md", "the notes\n");
    two_wait(cx, &scene, &notes);
    assert_eq!(waiting_now(cx, &scene), 2, "the two messages wait in the Thread that is about to be switched");
    assert_eq!(field_and_files(cx, &scene).0, "", "and nothing is written in its field");

    choose(cx, &scene, "Codex");
    let (words, files) = field_and_files(cx, &scene);
    assert_eq!(words, "run them again\n\nand read the notes", "what was sent is in the field of the Thread that goes on, a paragraph for each, in the order it was sent");
    assert_eq!(files.len(), 1, "the file of the second message goes along, once: {files:?}");
    assert!(files[0].ends_with("notes.md"), "{files:?}");
    assert_eq!(waiting_now(cx, &scene), 0, "the old queue is not shown in the new Thread as if it still waited there");
}

#[gpui_kit::test]
fn what_is_written_in_the_field_stays_and_the_messages_that_waited_stand_in_front_of_it(cx: &mut TestAppContext) {
    let _store = no_accounts("switch-waiting-draft");
    let scene = at_its_limit(cx, "switch-waiting-draft", "Claude Code", &THREE, false, true);
    let notes = scene._home.write("project/notes.md", "the notes\n");
    two_wait(cx, &scene, &notes);
    cx.update_window(scene.handle, |_, window, cx| {
        let chat = scene.ws.read(cx).panes[&PANE].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx));
    })
    .unwrap();

    choose(cx, &scene, "Codex");
    let (words, files) = field_and_files(cx, &scene);
    assert_eq!(words, "run them again\n\nand read the notes\n\nhalf a thought", "the messages that waited stand in front, in the order they were sent, and the words that were written stay as they were");
    assert_eq!(files.len(), 1, "{files:?}");
}

#[gpui_kit::test]
fn a_thread_with_no_message_waiting_goes_on_with_its_field_as_it_was(cx: &mut TestAppContext) {
    let _store = no_accounts("switch-waiting-none");
    let scene = at_its_limit(cx, "switch-waiting-none", "Claude Code", &THREE, false, true);
    cx.update_window(scene.handle, |_, window, cx| {
        let chat = scene.ws.read(cx).panes[&PANE].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx));
    })
    .unwrap();

    choose(cx, &scene, "Codex");
    let (words, files) = field_and_files(cx, &scene);
    assert_eq!(words, "half a thought", "nothing is added to the words of a Thread that had nothing waiting");
    assert!(files.is_empty(), "{files:?}");
}
