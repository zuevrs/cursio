//! A move of the queue names the words of the message that moves (b4841): where the queue moved while the hand was on its way, the program finds the message by them and swaps it with
//! the neighbour that was meant, and where the message is not waiting any more nothing is swapped.

use super::*;

/// A turn at work and these messages waiting behind it.
fn at_work_with(waiting: &[&str]) -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..chatty() });
    talk.up();
    for words in waiting {
        talk.says(chat::Input::Say { text: (*words).into(), files: vec![] });
    }
    talk.heard();
    talk
}

fn move_of(from: usize, to: usize, text: Option<&str>) -> chat::Input {
    chat::Input::QueueMove { from, to, text: text.map(str::to_string) }
}

#[test]
fn a_move_by_places_alone_swaps_the_two_places_as_it_always_did() {
    let mut talk = at_work_with(&["second", "third"]);
    talk.says(move_of(0, 1, None));
    // MENDED to the new fact: after a change of its queue the program also names its lines (`QueueFacts`), so that a window can pick them by name.
    assert_eq!(talk.heard(), [chat::Event::QueueMoved { from: 0, to: 1 }, chat::queue_join::names_of(&[(2, "third"), (1, "second")])]);
    assert_eq!(talk.engine.waiting(), ["third", "second"]);
    talk.says(move_of(0, 5, None));
    assert!(talk.heard().is_empty(), "a place that is not in the queue is nothing to swap with");
}

#[test]
fn a_move_with_the_words_swaps_the_line_that_has_them_where_the_queue_moved_to() {
    let mut talk = at_work_with(&["second", "third", "fourth"]);
    // The window saw second, third and fourth, and moved "fourth" up one place (2 to 1). The turn ended meanwhile and "second" was taken up: the queue is third, fourth.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    assert_eq!(talk.engine.waiting(), ["third", "fourth"]);
    talk.says(move_of(2, 1, Some("fourth")));
    // MENDED to the new fact: after a change of its queue the program also names its lines (`QueueFacts`), so that a window can pick them by name.
    assert_eq!(
        talk.heard(),
        [chat::Event::QueueMoved { from: 1, to: 0 }, chat::queue_join::names_of(&[(3, "fourth"), (2, "third")])],
        "fourth is where it moved to, and the line that it was to swap with moved as far"
    );
    assert_eq!(talk.engine.waiting(), ["fourth", "third"]);
}

#[test]
fn a_move_whose_message_is_not_waiting_any_more_swaps_nothing_and_the_place_decides_among_equal_words() {
    let mut talk = at_work_with(&["same", "other", "same"]);
    // The line that the place names has the words: it is that one, though another line has them too.
    talk.says(move_of(2, 1, Some("same")));
    assert_eq!(talk.engine.waiting(), ["same", "same", "other"]);
    talk.heard();
    // Its words are not waiting (it was taken back, or is at work): nothing is swapped, not the two lines that the places name.
    talk.says(move_of(1, 0, Some("gone")));
    assert!(talk.heard().is_empty());
    assert_eq!(talk.engine.waiting(), ["same", "same", "other"]);
}

#[test]
fn a_line_that_came_to_the_queue_after_the_window_looked_is_not_the_one_that_moves_when_the_message_goes_back_to_its_place() {
    // The window saw `one` and `three` wait (`two` was taken back to be changed), told the changed message, which stands last of what it saw, and asks it to be moved to the second place. A
    // worker's notice came to the queue between that view and the telling, so the message stands last of four, behind the notice.
    let notice = "[cursio] Worker w on devbox is waiting for an answer: Which branch?";
    let waiting = ["one", "three", notice, "two, changed"];
    let mut by_words = at_work_with(&waiting);
    by_words.says(move_of(2, 1, Some("two, changed")));
    assert_eq!(by_words.engine.waiting(), ["one", "three", "two, changed", notice], "the message passed the notice that came after the view, and no other line moved");
    // By the places alone, as an older window asks it, the place is the notice's: it goes before `three` and the changed message stays last.
    let mut by_places = at_work_with(&waiting);
    by_places.says(move_of(2, 1, None));
    assert_eq!(by_places.engine.waiting(), ["one", notice, "three", "two, changed"], "the fault that the words end: the notice is moved and the message is not");
    // A message that is not waiting any more (its turn began) is moved by no move: the notice stays where it is.
    let mut gone = at_work_with(&["one", "three", notice]);
    gone.says(move_of(2, 1, Some("two, changed")));
    assert!(gone.heard().is_empty());
    assert_eq!(gone.engine.waiting(), ["one", "three", notice]);
}
