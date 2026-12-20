//! What is left of the words of a Thread when the switch breaks its turn off (`build221`, question 2).
//!
//! The card of a Thread at work asks first (`Claude Code is at work. Show Terminal again to break it off ...`: pinned in `switch_back_tests`), and the press that answers
//! it ends the adapter with the pane. What the person had typed in the field is saved with the pane (`draft_save_now`) and is in the field of the Thread that comes back
//! (`switch_draft_tests`). A message that was SENT while the agent was busy is another thing: the agent's adapter holds it in its queue and the Thread shows it as a
//! row that waits for its turn, and that queue ended with the pane, so words the person had sent were gone with no word of it. A stop gives the queue back in the field
//! (`engine::turns`, `dropped_queue`), and so does the switch now. The panes are stand-ins (`switch_back_tests`); no agent runs.

use super::switch_back_tests::{scene, with};
use super::switch_unwritten_tests::{let_card_in, note_of, screen_is_up};
use super::*;
use crate::chat::Event;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::Path;

/// What is in the field of the Thread in `pane`.
fn field_of(workspace: &Entity<Workspace>, pane: PaneId, cx: &gpui_kit::App) -> String {
    let chat = workspace.read(cx).panes[&pane].chat.clone().unwrap_or_else(|| panic!("pane {pane} shows no Thread"));
    chat.read(cx).draft(cx)
}

/// The press of the switch that asks, and the one that answers it a moment later: the pane that takes the place of `pane`.
fn broken_off(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> PaneId {
    with(cx, handle, workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        assert_eq!(ws.tabs[0].focused, pane, "the first press only asks");
        assert!(note_of(ws, pane).is_some_and(|note| note.contains("break it off")), "{:?}", note_of(ws, pane));
        ws.switching.age_for_test(Duration::from_secs(1));
        ws.switch_form_with(pane, None, false, window, cx);
        ws.tabs[0].focused
    })
}

#[gpui_kit::test]
fn the_messages_that_wait_for_their_turn_are_in_the_field_with_the_words_when_the_turn_is_broken_off_and_the_thread_comes_back(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("at-work-queue");
    let (_guard, handle, workspace) = scene(cx, 140, Form::Chat, "words-at-work", true);
    cx.run_until_parked();
    // Two messages were sent while the agent was busy and wait for it, and a third is typed and not sent.
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.panes[&140].terminal.update(cx, |terminal, cx| {
            let waiting = |text: &str| Event::User { text: text.into(), queued: true, files: vec!["/tmp/project/notes.md".to_string()] };
            terminal.hears(&[waiting("and then the second one"), Event::User { text: "and the third".into(), queued: true, files: Vec::new() }], cx);
        });
        let chat = ws.panes[&140].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx));
    });
    assert_eq!(cx.update(|cx| field_of(&workspace, 140, cx)), "half a thought");

    let screen = broken_off(cx, handle, &workspace, 140);
    assert_ne!(screen, 140, "the second press, after the question could be read, switches");
    // What the person sent and typed is in the draft of the session, in the order it was said: the waiting messages first, each in a paragraph of its own.
    let kept = crate::scrollsave::read_chat_draft_in(drafts.path(), &["chat-session::words-at-work".to_string()]).expect("the words are kept for the session");
    assert_eq!(kept.text, "and then the second one\n\nand the third\n\nhalf a thought", "{kept:?}");
    assert_eq!(kept.files, ["/tmp/project/notes.md"], "the file of the message that waited goes with it, once");

    // The screen comes up and the person goes back to the Thread: the words are in its field.
    with(cx, handle, &workspace, |ws, _, cx| {
        screen_is_up(ws, screen, "claude", Path::new("/tmp/project"), cx);
        let_card_in(ws, screen, Duration::from_millis(400));
        ws.watch_switch(screen, cx);
        ws.panes.get_mut(&screen).expect("the pane").switching = None;
    });
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(screen, None, false, window, cx);
        let thread = ws.tabs[0].focused;
        ws.panes[&thread].terminal.update(cx, |terminal, cx| {
            let told = [Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some("words-at-work".into()) }];
            terminal.hears(&told, cx);
        });
        thread
    });
    assert_ne!(thread, screen);
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| field_of(&workspace, thread, cx)), "and then the second one\n\nand the third\n\nhalf a thought");
}

#[gpui_kit::test]
fn a_thread_with_nothing_waiting_has_only_its_own_words_after_the_turn_is_broken_off(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("at-work-plain");
    let (_guard, handle, workspace) = scene(cx, 141, Form::Chat, "only-words", true);
    cx.run_until_parked();
    with(cx, handle, &workspace, |ws, window, cx| {
        let chat = ws.panes[&141].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx));
    });
    let screen = broken_off(cx, handle, &workspace, 141);
    assert_ne!(screen, 141);
    let kept = crate::scrollsave::read_chat_draft_in(drafts.path(), &["chat-session::only-words".to_string()]).expect("the words are kept for the session");
    assert_eq!(kept.text, "half a thought", "nothing was added to what was typed");
    assert!(kept.files.is_empty(), "{kept:?}");
}

/// How many messages wait behind the turn, as rows of the Thread in `pane`.
fn rows_waiting(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> usize {
    ws.panes[&pane].terminal.read(cx).chat().map_or(0, |log| log.items.iter().filter(|item| matches!(item, crate::chat::Item::User { queued: true, .. })).count())
}

// A draft that cannot be kept is a refusal, and the same press goes through once it can. The queue of the agent ends with the pane, so the messages go into the draft first and the pane is let go of
// only when they are in it whole: where they cannot be kept (here, a folder stands where the file of the pane's draft should be) the pane stays, with its queue and its field, and says so; nothing is
// written under the session, so the messages are in no draft while they wait in the queue; and the press that comes after, with the folder gone, asks again and carries each of them once.
#[gpui_kit::test]
fn when_the_draft_cannot_be_kept_the_thread_stays_with_its_waiting_messages_and_the_next_press_carries_them_once(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("at-work-refused");
    let (_guard, handle, workspace) = scene(cx, 142, Form::Chat, "words-refused", true);
    cx.run_until_parked();
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.panes[&142].terminal.update(cx, |terminal, cx| {
            let waiting = |text: &str| Event::User { text: text.into(), queued: true, files: vec!["/tmp/project/notes.md".to_string()] };
            terminal.hears(&[waiting("and then the second one"), Event::User { text: "and the third".into(), queued: true, files: Vec::new() }], cx);
        });
        let chat = ws.panes[&142].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx));
    });
    let session = vec!["chat-session::words-refused".to_string()];
    let blocked = crate::scrollsave::draft_path(drafts.path(), "chat-pane::142");
    std::fs::create_dir_all(&blocked).unwrap();

    let (pane, note, rows) = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(142, None, false, window, cx);
        assert!(note_of(ws, 142).is_some_and(|note| note.contains("break it off")), "the turn is at work: the first press asks");
        ws.switching.age_for_test(Duration::from_secs(1));
        ws.switch_form_with(142, None, false, window, cx);
        (ws.tabs[0].focused, note_of(ws, 142), rows_waiting(ws, 142, cx))
    });
    assert_eq!(pane, 142, "the press that answers is refused: the pane is not let go of");
    assert!(note.is_some_and(|note| note.contains("could not be kept") && note.contains("the Thread stays as it is")), "the pane says why");
    assert_eq!(rows, 2, "the two messages still wait in the queue of the agent that is still there");
    assert_eq!(cx.update(|cx| field_of(&workspace, 142, cx)), "half a thought", "and the field is as it was");
    assert!(
        crate::scrollsave::read_chat_draft_in(drafts.path(), &session).is_none_or(|kept| !kept.text.contains("and then the second one")),
        "no draft holds the messages while the queue does (a line held in both would be said twice)"
    );

    // The cause is gone: the press asks again, and the one that answers carries every message once.
    std::fs::remove_dir_all(&blocked).unwrap();
    let screen = broken_off(cx, handle, &workspace, 142);
    assert_ne!(screen, 142, "the same press switches now");
    let kept = crate::scrollsave::read_chat_draft_in(drafts.path(), &session).expect("the words are kept for the session");
    assert_eq!(kept.text, "and then the second one\n\nand the third\n\nhalf a thought", "{kept:?}");
    assert_eq!(kept.files, ["/tmp/project/notes.md"], "the file of the message that waited goes with it, once");
    assert_eq!(kept.text.matches("and the third").count(), 1, "each message once: the refusal left none behind");
}
