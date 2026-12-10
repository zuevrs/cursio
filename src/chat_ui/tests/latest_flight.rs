//! What the view keeps of a message that was sent and has not come into the conversation yet (`latest::Latest`), with no window and no clock: it is in flight from the press of Send
//! until the message is among the items, and for no other message. The round button stays the arrow for as long as it is, so the frames between the press and the agent's telling
//! the message back have no blink of the microphone. Nothing here moves the list: a message that is sent goes to the end like every other row.

use crate::chat::Item;
use crate::chat_ui::latest::Latest;

fn thought() -> Item {
    Item::Thought("a thought".into())
}

fn user(queued: bool) -> Item {
    Item::User { text: "go".into(), queued, files: Vec::new() }
}

#[test]
fn a_message_sent_from_the_end_is_in_flight_until_it_comes_into_the_conversation() {
    let mut latest = Latest::default();
    assert!(!latest.in_flight(3), "nothing was sent");
    latest.sent(true, false, 3);
    assert!(latest.in_flight(3), "sent, and the conversation has as many items as it had");
    latest.arrived(&[thought(), thought(), thought()]);
    assert!(latest.in_flight(3), "nothing has come after it yet");
    latest.arrived(&[thought(), thought(), thought(), user(false)]);
    assert!(!latest.in_flight(3), "the message is among the items, whatever count a look asks with");
    assert!(!latest.in_flight(4));
}

#[test]
fn a_message_that_waits_for_a_turn_is_not_the_one_that_was_sent() {
    let mut latest = Latest::default();
    latest.sent(true, true, 3);
    assert!(!latest.in_flight(3), "a message that waits has no row yet and changes nothing");
    latest.sent(true, false, 3);
    latest.arrived(&[thought(), thought(), thought(), user(true)]);
    assert!(latest.in_flight(3), "a message that waits among the items is another one");
    latest.arrived(&[thought(), thought(), thought(), user(true), user(false)]);
    assert!(!latest.in_flight(3), "the one that was sent has come");
}

#[test]
fn a_message_sent_from_above_the_end_and_a_conversation_that_got_shorter_are_in_flight_for_no_frame() {
    let mut latest = Latest::default();
    latest.sent(false, false, 3);
    assert!(!latest.in_flight(3), "a reader who sent from further up has nothing in flight: the list is put to the end all the same");
    latest.sent(true, false, 5);
    assert!(latest.in_flight(5));
    latest.arrived(&[thought(), thought()]);
    assert!(!latest.in_flight(2), "the conversation began again: what was sent before is not waited for");
}
