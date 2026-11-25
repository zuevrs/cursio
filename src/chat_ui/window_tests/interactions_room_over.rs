//! What the window draws over a message that waits for room under the limit on how many Threads work at once when the program of the pane ends (`Event::Over`), from the audit of the
//! Thread's states against the events that reach it: the message stays in the card of the chip `Queue` as every queued message does (`interactions_over`), and the note that says what
//! it waits for is gone, for no turn will begin in a Thread that is over. The program of the pane tells it by hand: no agent runs.

use super::composer_and_bar::frames_of;
use super::foot_height::frames_with_card;
use super::held_messages::hear;
use super::*;
use crate::chat::{Event, WorkWait};

#[gpui_kit::test]
fn a_message_that_waited_for_room_has_no_note_over_it_in_a_thread_whose_program_is_gone(cx: &mut TestAppContext) {
    let said = vec![Event::User { text: "write the notes".into(), queued: true, files: Vec::new() }, Event::WorkWait { wait: Some(WorkWait { working: 2, limit: 2 }) }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let drawn = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        assert!(drawn.contains_key("chat-queue-room"), "while the message waits, the note says what for: {:?}", drawn.keys().collect::<Vec<_>>());
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![Event::Over]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).room_words(cx), None, "nothing waits for room in a Thread that is over");
        let drawn = frames_of(window, cx);
        assert!(!drawn.contains_key("chat-queue-room"), "the note is not drawn over a message that no turn will begin: {:?}", drawn.keys().collect::<Vec<_>>());
    })
    .unwrap();
}
