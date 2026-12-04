//! The move of a queued message on the wire, and what the log keeps of the moves and the takings-back that it made itself, by their places (b4841, b5328): the words ride beside the places and are left out
//! where none are told, so that an older window and an older server read each other; and a change that found nothing to change is not kept as one that the program's word of it
//! is the echo of, which would drop the word of the next change that is a real one.

use super::*;

fn waiting(texts: &[&str]) -> ChatLog {
    let mut log = ChatLog::default();
    for text in texts {
        log.apply(Event::User { text: (*text).into(), queued: true, files: Vec::new() });
    }
    log
}

fn words(log: &ChatLog) -> Vec<&str> {
    log.items.iter().filter_map(|item| if let Item::User { text, queued: true, .. } = item { Some(text.as_str()) } else { None }).collect()
}

fn swap(from: usize, to: usize) -> usize {
    ChatLog::QUEUE_SWAP_TAG + ((from & 0xfff) << 12) + (to & 0xfff)
}

#[test]
fn the_words_of_a_move_ride_beside_its_places_and_a_move_of_an_older_window_is_read() {
    let told = Input::QueueMove { from: 2, to: 1, text: Some("third".into()) };
    assert_eq!(serde_json::to_string(&told).unwrap(), r#"{"t":"queue_move","from":2,"to":1,"text":"third"}"#);
    let old = r#"{"t":"queue_move","from":2,"to":1}"#;
    assert_eq!(serde_json::from_str::<Input>(old).unwrap(), Input::QueueMove { from: 2, to: 1, text: None }, "an older window says no words");
    assert_eq!(serde_json::to_string(&Input::QueueMove { from: 2, to: 1, text: None }).unwrap(), old, "a move with no words is told as it always was, byte for byte");
}

#[test]
fn a_swap_that_found_no_row_is_not_counted_and_the_word_of_the_next_move_is_heard() {
    let mut log = waiting(&["one", "two"]);
    // A place that the window's rows do not have: nothing is swapped, and nothing is counted.
    log.spent(swap(1, 5));
    assert!(log.optimistic_swaps.is_empty());
    log.apply(Event::QueueMoved { from: 0, to: 1 });
    assert_eq!(words(&log), ["two", "one"], "the program's word of a move that was made is heard");
    // A swap that was made is counted, and the program's word of it is its echo, which is not applied twice.
    log.spent(swap(1, 0));
    assert_eq!(words(&log), ["one", "two"]);
    assert_eq!(log.optimistic_swaps, [(1, 0)], "the places of the swap that was made are kept, and the word that names them is its echo (b5328)");
    log.apply(Event::QueueMoved { from: 1, to: 0 });
    assert_eq!(words(&log), ["one", "two"]);
    assert!(log.optimistic_swaps.is_empty());
}

#[test]
fn a_taking_back_that_found_no_row_is_not_counted_and_the_word_of_the_next_one_is_heard() {
    let mut log = waiting(&["one", "two"]);
    log.spent(ChatLog::UNQUEUE_TAG + 7);
    assert!(log.optimistic_unqueues.is_empty());
    assert_eq!(words(&log), ["one", "two"]);
    log.apply(Event::Unqueued { at: 0 });
    assert_eq!(words(&log), ["two"], "the program's word of a line that was taken back is heard");
    log.spent(ChatLog::UNQUEUE_TAG);
    assert!(words(&log).is_empty());
    assert_eq!(log.optimistic_unqueues, [0], "the place of the line that was taken back is kept (b5328)");
    log.apply(Event::Unqueued { at: 0 });
    assert!(log.optimistic_unqueues.is_empty(), "the echo of the one that was taken back here is let go");
}
