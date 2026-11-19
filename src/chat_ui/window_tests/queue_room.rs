//! A message that waits for room under the limit on how many Threads work at once (`acp/engine/room.rs`) is a message that waits: a row of the card of the
//! chip `Queue`, with a note over it that says what it waits for. The Thread is not at work, so the field offers no Stop, and nothing marks it as failed.
//! Each test is told the way the program of the pane tells it (`chat::Event`s by hand: no agent runs).

use super::composer_and_bar::frames_of;
use super::foot_height::frames_with_card;
use super::held_messages::hear;
use super::*;
use crate::chat::{Event, WorkWait};

/// The message that waits, and what it waits for: `working` Threads are at work and `limit` may be.
fn waits(working: u32, limit: u32) -> Vec<Event> {
    vec![
        Event::User { text: "write the notes".into(), queued: true, files: Vec::new() },
        Event::WorkWait { wait: Some(WorkWait { working, limit }) },
    ]
}

#[gpui_kit::test]
fn a_message_that_waits_for_room_is_a_row_of_the_queue_with_a_note_over_it_that_says_what_it_waits_for(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, waits(2, 2));
    cx.update_window(handle, |_, window, cx| {
        let drawn = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        let (Some(head), Some(note), Some(row)) = (drawn.get("chat-queued-head"), drawn.get("chat-queue-room"), drawn.get("chat-queued-row-0")) else {
            panic!("the card has its head, the note and the row: {:?}", drawn.keys().collect::<Vec<_>>());
        };
        assert!(head.1 < note.1 && note.1 < row.1, "the note stands between the head and the line it is about: {head:?} {note:?} {row:?}");
        assert_eq!(view.read(cx).room_words(cx).as_deref(), Some("Waiting for a Thread to stop \u{b7} 2 of 2 are working"));
        // It waits: nothing is at work, so the field does not offer Stop, and the Thread is told as neither working nor failed.
        assert!(!drawn.contains_key("chat-stop"), "{:?}", drawn.keys().collect::<Vec<_>>());
        let log = terminal.read(cx).chat().expect("a conversation");
        assert!(log.working.is_none() && !log.over, "no turn is at work, and none failed");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_note_follows_the_numbers_and_is_gone_when_the_wait_is_over(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, waits(3, 2));
    cx.update_window(handle, |_, window, cx| {
        frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        assert_eq!(view.read(cx).room_words(cx).as_deref(), Some("Waiting for a Thread to stop \u{b7} 3 of 2 are working"), "a limit that was lowered is told as it stands");
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![Event::WorkWait { wait: Some(WorkWait { working: 2, limit: 2 }) }]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).room_words(cx).as_deref(), Some("Waiting for a Thread to stop \u{b7} 2 of 2 are working"));
        assert!(frames_of(window, cx).contains_key("chat-queue-room"));
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![Event::WorkWait { wait: None }]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).room_words(cx), None);
        let drawn = frames_of(window, cx);
        assert!(!drawn.contains_key("chat-queue-room"), "the note is not drawn, and is not named: {:?}", drawn.keys().collect::<Vec<_>>());
        assert!(drawn.contains_key("chat-queued-strip"), "the message is still in the queue until its turn begins");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_waits_for_anything_else_has_no_such_note(cx: &mut TestAppContext) {
    let said = vec![Event::User { text: "write the notes".into(), queued: true, files: Vec::new() }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let drawn = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        assert!(drawn.contains_key("chat-queued-row-0"), "{:?}", drawn.keys().collect::<Vec<_>>());
        assert!(!drawn.contains_key("chat-queue-room") && view.read(cx).room_words(cx).is_none());
    })
    .unwrap();
}
