//! What a message that was taken back into the field to be changed (`edit_session.rs`) comes to when the program of the pane ends while it is there, from the audit of the Thread's
//! states against the events that reach it: Cancel puts a message back in the queue of the program, and a program that has ended has no queue to take it, so the message
//! waits for the Thread to come back, where the words typed in such a Thread wait (`resume_by_message.rs`), and nothing is told to a program that is not there. The program of
//! the pane is told by hand: no agent runs.

use super::held_messages::hear;
use super::*;
use crate::chat::Event;

/// A turn at work, and three follow-ups that wait behind it.
fn three_wait() -> Vec<Event> {
    let user = |text: &str, queued: bool| Event::User { text: text.into(), queued, files: Vec::new() };
    vec![user("Running turn", false), Event::Working { doing: Some("Inspecting".into()), secs: 3 }, user("one", true), user("two", true), user("three", true)]
}

#[gpui_kit::test]
fn a_message_taken_back_to_be_changed_waits_for_the_thread_to_come_back_when_its_program_ended_and_is_told_to_nobody(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_wait());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), Vec::new(), window, cx));
        assert!(view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "two");
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![Event::Over]);
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        view.update(cx, |view, cx| view.cancel_edit(window, cx));
        assert!(!view.read(cx).editing_what_was_said(), "Cancel ends the session");
        assert!(said_so().is_empty(), "the program is gone, and nobody is told to take the message: {:?}", said_so());
        assert_eq!(view.read(cx).held_words(), ["two"], "the message is not lost: it waits for the Thread to come back");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_taken_back_to_be_changed_goes_back_to_its_place_in_the_queue_while_the_program_is_there(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_wait());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), Vec::new(), window, cx));
        forget_told();
        view.update(cx, |view, cx| view.cancel_edit(window, cx));
        assert!(view.read(cx).held_words().is_empty(), "nothing waits for a Thread to come back where the program is there: {:?}", view.read(cx).held_words());
        assert_eq!(said_so().len(), 2, "the message is told again, and moved to the place that it had: {:?}", said_so());
    })
    .unwrap();
}
