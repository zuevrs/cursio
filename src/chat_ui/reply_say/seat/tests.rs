//! Where the row of a message that a reply put in a Thread stands (`seat_in`), read by the name that the Thread gave the row: what is done to the queue around it (a message taken out, two that
//! change places, one sent now, rows told again, a program that ends) is never the turn of the message itself. The rows are the ones that a Thread's program tells, made by hand; nothing real is
//! started. A place is a number among the messages of the person's that the agent has been told, as the book of what was sent counts them.

use super::*;
use crate::chat::queue_join::Words;
use crate::chat::{Event, How};
use crate::testkit::small::{log_of, user};

/// What the sheet asks of the Thread (`ChatView::reply_seat`), with the rows of the log in hand.
fn reply_seat(log: &ChatLog, place: Option<usize>, pin: Option<RowId>) -> Option<(Seat, Option<RowId>)> {
    seat_in(log, place, pin)
}

fn queued(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

fn working() -> Event {
    Event::Working { doing: Some("reading".into()), secs: 1 }
}

fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

fn words(text: &str) -> Words {
    Words { text: text.into(), files: Vec::new() }
}

/// A Thread at work on its first message, with the messages of `waiting` behind that turn in the order that they were told: the first of them is the second message of the person's.
fn at_work(waiting: &[&str]) -> ChatLog {
    let mut told = vec![hello(), user("first"), Event::Started, working()];
    told.extend(waiting.iter().map(|text| queued(text)));
    log_of(told)
}

/// What the sheet does the first time that the book lets go of the message of a reply: the Thread names the row at the message's `place` and says that it waits.
fn named_at(log: &ChatLog, place: usize) -> RowId {
    let (seat, name) = reply_seat(&log, Some(place), None).expect("the rows can be read");
    assert_eq!(seat, Seat::Waiting, "the row at that place waits for its turn");
    name.expect("a row that is there has a name")
}

/// Where the row that has this name stands now.
fn seat_of(log: &ChatLog, name: RowId) -> Seat {
    reply_seat(&log, None, Some(name)).expect("a name is something to go by").0
}

/// The turn at work ends and the agent begins the message that has waited longest.
fn next_turn(log: &mut ChatLog) {
    log.apply(done());
    log.apply(Event::Started);
}

#[test]
fn a_waiting_reply_has_its_turn_when_its_own_row_begins_and_not_when_another_does() {
    // The agent is at work on "first"; a message of the person's own waits, and the reply behind it: the reply is the third message of the person's.
    let mut log = at_work(&["mine", "the reply"]);
    let reply = named_at(&log, 3);
    next_turn(&mut log);
    assert_eq!(seat_of(&log, reply), Seat::Waiting, "the turn that began is the message's that stood before it");
    next_turn(&mut log);
    assert_eq!(seat_of(&log, reply), Seat::Turn);
}

#[test]
fn a_reply_that_the_person_moves_later_in_the_queue_is_not_received_by_the_turn_of_the_message_that_passed_it() {
    let mut log = at_work(&["the reply", "mine"]);
    let reply = named_at(&log, 2);
    // The person moves the reply down a place: the agent will begin "mine" first.
    log.apply(Event::QueueMoved { from: 0, to: 1 });
    assert_eq!(seat_of(&log, reply), Seat::Waiting);
    next_turn(&mut log);
    assert_eq!(seat_of(&log, reply), Seat::Waiting, "the second turn is another message's: counted by place it was the reply's");
    next_turn(&mut log);
    assert_eq!(seat_of(&log, reply), Seat::Turn);
}

#[test]
fn a_reply_that_the_person_moves_earlier_has_its_turn_first_and_is_seen_to_have_it_at_once() {
    let mut log = at_work(&["mine", "the reply"]);
    let reply = named_at(&log, 3);
    log.apply(Event::QueueMoved { from: 1, to: 0 });
    assert_eq!(seat_of(&log, reply), Seat::Waiting);
    next_turn(&mut log);
    assert_eq!(seat_of(&log, reply), Seat::Turn, "the first turn after the move is the reply's, however many turns that makes");
}

#[test]
fn a_message_that_is_sent_now_ahead_of_a_reply_takes_nothing_of_its_turn() {
    // Send now moves the message to the front of the queue and steers it into the turn that is at work: it is a row of that turn, and the reply still waits behind it.
    let mut log = at_work(&["the reply", "urgent"]);
    let reply = named_at(&log, 2);
    log.apply(Event::QueueMoved { from: 1, to: 0 });
    log.apply(Event::Started);
    assert_eq!(seat_of(&log, reply), Seat::Waiting, "the turn at work took the other message in; the reply has not begun");
    next_turn(&mut log);
    assert_eq!(seat_of(&log, reply), Seat::Turn, "and when that turn ends the reply is the one that begins");
}

#[test]
fn a_reply_that_is_taken_out_of_the_queue_is_gone_whatever_else_waits_and_whoever_begins() {
    let mut log = at_work(&["mine", "the reply", "also mine"]);
    let reply = named_at(&log, 3);
    log.apply(Event::Unqueued { at: 1 });
    assert_eq!(seat_of(&log, reply), Seat::Gone);
    next_turn(&mut log);
    assert_eq!(seat_of(&log, reply), Seat::Gone, "the turn that began is the message's that stood before it");
    next_turn(&mut log);
    assert_eq!(seat_of(&log, reply), Seat::Gone, "and the next is the message's that stood after it: counted by place that was the reply's");
}

#[test]
fn a_message_that_is_taken_out_before_the_reply_moves_neither_its_turn_nor_its_name() {
    let mut log = at_work(&["mine", "the reply"]);
    let reply = named_at(&log, 3);
    log.apply(Event::Unqueued { at: 0 });
    assert_eq!(seat_of(&log, reply), Seat::Waiting);
    next_turn(&mut log);
    assert_eq!(seat_of(&log, reply), Seat::Turn, "it is the next to begin: counted by place it was a row that never came");
}

#[test]
fn a_stop_that_empties_the_queue_takes_every_row_of_it_and_what_comes_after_is_no_turn_of_theirs() {
    let mut log = at_work(&["the reply", "mine"]);
    let (reply, mine) = (named_at(&log, 2), named_at(&log, 3));
    // A stop gives the queue back message by message, and the words go to the field of the Thread.
    log.apply(Event::Unqueued { at: 0 });
    log.apply(Event::Unqueued { at: 0 });
    assert_eq!((seat_of(&log, reply), seat_of(&log, mine)), (Seat::Gone, Seat::Gone));
    // The person writes another message in that Thread and the agent takes it up: a row of its own.
    log.apply(done());
    log.apply(user("and then"));
    log.apply(Event::Started);
    assert_eq!((seat_of(&log, reply), seat_of(&log, mine)), (Seat::Gone, Seat::Gone));
}

#[test]
fn a_reply_that_the_person_took_back_to_edit_is_not_the_row_that_stands_at_its_place_with_the_edited_words() {
    let mut log = at_work(&["the reply"]);
    let reply = named_at(&log, 2);
    log.apply(Event::Unqueued { at: 0 });
    log.apply(queued("the reply, edited"));
    assert_eq!(seat_of(&log, reply), Seat::Gone, "the words were taken back, and what is queued again is a message of the person's own");
    // The edited words stand where the reply stood and are a row of their own: no name of the reply finds it.
    let (at_place, other) = reply_seat(&log, Some(2), None).expect("the rows can be read");
    assert_eq!(at_place, Seat::Waiting);
    assert_ne!(other, Some(reply));
    next_turn(&mut log);
    assert_eq!(seat_of(&log, reply), Seat::Gone, "the turn that began is the edited message's");
}

#[test]
fn two_replies_of_the_same_words_to_one_thread_are_two_rows_with_a_turn_each() {
    let mut log = at_work(&["the reply", "the reply"]);
    let (first, second) = (named_at(&log, 2), named_at(&log, 3));
    assert_ne!(first, second);
    log.apply(Event::Unqueued { at: 0 });
    assert_eq!((seat_of(&log, first), seat_of(&log, second)), (Seat::Gone, Seat::Waiting));
    next_turn(&mut log);
    assert_eq!((seat_of(&log, first), seat_of(&log, second)), (Seat::Gone, Seat::Turn), "the turn that began is the second one's, and the first is not received by it");
}

#[test]
fn a_reply_that_is_combined_with_another_waiting_line_is_no_row_of_its_own_any_more() {
    let mut log = at_work(&["the reply", "mine"]);
    let reply = named_at(&log, 2);
    log.apply(Event::QueueReplaced { at: 0, count: 2, with: vec![words("the reply\n\nmine")] });
    assert_eq!(seat_of(&log, reply), Seat::Gone, "one line stands where two stood: its row is the line's, and nothing here says that it is the reply's");
}

#[test]
fn a_message_that_was_steered_into_the_turn_and_goes_back_to_the_queue_keeps_its_name_and_waits_again() {
    let mut log = at_work(&["the reply"]);
    let reply = named_at(&log, 2);
    log.apply(Event::Started);
    assert_eq!(seat_of(&log, reply), Seat::Turn, "the turn at work took it in");
    // The agent gives it back. Mended to the NEW fact: the program says which message it is by an event of its own, so the row of the turn goes to the front of the queue with its name, and the sheet
    // reads that the message waits (it read it as gone before, and kept saying that the turn had it).
    log.apply(Event::SteerGivenBack { text: "the reply".into(), files: Vec::new() });
    assert_eq!(seat_of(&log, reply), Seat::Waiting, "the same row, back in the queue");
    // It begins its own turn when the one at work ends.
    next_turn(&mut log);
    assert_eq!(seat_of(&log, reply), Seat::Turn, "and it is received once that turn is its own");
}

#[test]
fn a_reply_that_the_turn_took_in_and_gave_back_is_the_one_that_waits_and_not_a_message_of_the_same_words() {
    let mut log = at_work(&["the reply"]);
    let reply = named_at(&log, 2);
    log.apply(Event::Started);
    // The person says the same words again while the reply is in the turn, and then the reply is given back: two rows wait, and the reply's name is on the one that was the reply.
    log.apply(queued("the reply"));
    log.apply(Event::SteerGivenBack { text: "the reply".into(), files: Vec::new() });
    assert_eq!(seat_of(&log, reply), Seat::Waiting);
    let waiting: Vec<usize> = (0..log.items.len()).filter(|at| matches!(log.items.get(*at), Some(Item::User { queued: true, .. }))).collect();
    assert_eq!(waiting.len(), 2, "both wait: {:?}", log.items);
    assert_eq!(log.items.place_of(reply), waiting.first().copied(), "the reply is first, as the program's queue holds it");
}

#[test]
fn the_same_words_said_again_while_the_reply_is_in_the_turn_are_a_row_of_their_own() {
    let mut log = at_work(&["the reply"]);
    let reply = named_at(&log, 2);
    log.apply(Event::Started);
    assert_eq!(seat_of(&log, reply), Seat::Turn, "the turn at work took it in");
    // The person says the same words again: a message that waits is a message of its own, and the row that the turn took in stays where it is, with its name.
    log.apply(queued("the reply"));
    assert_eq!(seat_of(&log, reply), Seat::Turn, "the name follows the row that was taken in, and no row that says the same takes it");
    let rows = log.items.iter().filter(|item| matches!(item, Item::User { text, .. } if text == "the reply")).count();
    assert_eq!(rows, 2, "the row of the turn and the row that waits");
}

#[test]
fn rows_that_a_cut_takes_away_take_their_names() {
    let mut log = at_work(&["the reply"]);
    let reply = named_at(&log, 2);
    let cut = log.items.iter().position(|item| matches!(item, Item::User { queued: true, .. })).expect("the reply waits");
    log.apply(Event::Truncated { keep: cut });
    assert_eq!(seat_of(&log, reply), Seat::Gone);
}

#[test]
fn rows_that_are_told_again_from_the_start_are_not_the_rows_that_a_name_was_given_to() {
    let mut log = at_work(&["the reply"]);
    let reply = named_at(&log, 2);
    // The program begins again and the Thread is told from the start: the history, and the queue that the program kept, which holds the very words of the reply.
    for event in [Event::Reset, hello(), user("first"), queued("the reply")] {
        log.apply(event);
    }
    assert_eq!(seat_of(&log, reply), Seat::Gone, "a row that says the same words at the same place is another row");
    let (waiting, now) = reply_seat(&log, Some(2), None).expect("the rows can be read");
    assert_eq!(waiting, Seat::Waiting);
    assert_ne!(now, Some(reply));
}

#[test]
fn a_name_is_of_one_thread_and_finds_nothing_in_another_that_looks_the_same() {
    let one = at_work(&["the reply"]);
    let other = at_work(&["the reply"]);
    let reply = named_at(&one, 2);
    assert_eq!(seat_of(&one, reply), Seat::Waiting);
    assert_eq!(seat_of(&other, reply), Seat::Gone, "the same words at the same place of another Thread are not the row of this one");
    named_at(&other, 2);
    assert_eq!(seat_of(&other, reply), Seat::Gone, "and not when the other Thread has named its rows too");
}

#[test]
fn a_program_that_ends_leaves_the_rows_of_its_queue_as_they_were() {
    let mut log = at_work(&["the reply"]);
    let reply = named_at(&log, 2);
    log.apply(Event::Over);
    assert!(log.over);
    assert_eq!(seat_of(&log, reply), Seat::Waiting, "the Thread keeps the words of the person: it is the sheet that does not say that a turn will come when no program is left to give it");
}

#[test]
fn the_row_of_the_message_is_found_by_its_place_once_and_a_place_that_has_no_row_says_so() {
    let mut log = log_of(vec![hello()]);
    log.put_early("typed before the agent was up".into(), Vec::new());
    log.apply(queued("the reply"));
    let early = log.early_row().expect("the first words stand as a row that waits for the agent");
    let (seat, name) = reply_seat(&log, Some(1), None).expect("the rows can be read");
    assert_eq!(seat, Seat::Waiting, "the first place is the first message that the agent has been told: this one waits behind it");
    let name = name.expect("a row that is there has a name");
    assert_eq!(log.items.place_of(name), Some(early + 1), "the row that was put before the agent was up is no place");
    assert_eq!(reply_seat(&log, Some(9), None), Some((Seat::Gone, None)), "no row stands where the book said it would");
    assert_eq!(reply_seat(&log, Some(0), None), Some((Seat::Gone, None)), "places count from one");
    assert_eq!(reply_seat(&log, None, None), None, "nothing to go by");
    // Once the row is named it is asked by its name, and the place is not looked at again.
    assert_eq!(reply_seat(&log, Some(9), Some(name)), Some((Seat::Waiting, Some(name))));
}
