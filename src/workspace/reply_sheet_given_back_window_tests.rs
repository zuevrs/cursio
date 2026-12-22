//! A message that the turn at work took in and then gave back (`chat/steered_back.rs`, `chat_ui/reply_say/seat.rs`, `reply_group.rs`): what the sheet of a reply says of it. The turn that went on had it, so
//! it is `Received`; the program that gives it back puts the same row at the front of the queue again, so it is `Queued` again, and `Received` only when its own turn begins. The Thread that did this is
//! told apart from the one beside it, which has its own agent and its own history and is never moved by it, and the same words said again by the person in the Thread of the reply are a message of their
//! own. The Threads are stand-in panes whose program tells what an agent tells; nothing real is started, and what the line says of a message is said by hand.

use super::*;
use crate::chat::{How, Item};
use crate::reply_group::Counts;

/// A message of the person's that the agent tells as one that has had its turn.
fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A message of the person's that the agent tells as one that waits for its turn.
fn waits(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

/// A turn is at work, begun by a message of the person's.
fn at_work() -> Vec<Event> {
    vec![user("build it"), Event::Started, Event::Working { doing: Some("thinking".into()), secs: 2 }]
}

/// The turn that is at work ends, and the message that waited longest begins its own.
fn next_turn() -> Vec<Event> {
    vec![Event::Done { how: How::Fine, words: String::new(), secs: 3 }, Event::Started, Event::Working { doing: Some("thinking".into()), secs: 1 }]
}

/// The agent does not keep the message that it took into the turn, and says which one it gives back.
fn gives_back(text: &str) -> Event {
    Event::SteerGivenBack { text: text.into(), files: Vec::new() }
}

/// What each row says of its message, in the order of the rows.
fn deliveries(seen: &Seen) -> Vec<Delivery> {
    seen.rows.iter().map(|row| row.3.clone()).collect()
}

/// How many messages of the person's the Thread of `pane` shows with these words, and how many of them wait for their turn.
fn rows_with(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, words: &str) -> (usize, usize) {
    cx.update(|cx| {
        let log = opened.2.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread");
        let said = log.items.iter().filter(|item| matches!(item, Item::User { text, .. } if text == words)).count();
        let waiting = log.items.iter().filter(|item| matches!(item, Item::User { text, queued: true, .. } if text == words)).count();
        (said, waiting)
    })
}

#[gpui_kit::test]
fn a_reply_that_the_turn_took_in_and_gave_back_is_queued_again_in_its_own_thread_and_the_thread_beside_it_is_not_moved(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[thread("work", 701, "Codex", "same", "s-busy"), thread("work", 702, "Claude Code", "same", "s-idle")]);
    // The first Thread is at work. The second has a history of its own: one question, answered.
    hear(cx, &opened, 701, at_work());
    hear(cx, &opened, 702, vec![user("an older question"), Event::Started, Event::Done { how: How::Fine, words: "an answer".into(), secs: 3 }]);
    open_for_tabs(cx, &opened, &[701, 702]);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    assert_eq!(said(), [("s-busy".to_string(), WORDS.to_string()), ("s-idle".to_string(), WORDS.to_string())], "each Thread is told the words once");
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::Heard);
    hear(cx, &opened, 701, vec![waits(WORDS)]);
    hear(cx, &opened, 702, vec![user(WORDS)]);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Queued, Delivery::Acknowledged], "the busy one has it behind its turn, the idle one began a turn with it");
    // The agent takes the message that waited into the turn that goes on: the turn has it.
    hear(cx, &opened, 701, vec![Event::Started]);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Acknowledged], "the turn that goes on has it");
    assert_eq!(rows_with(cx, &opened, 701, WORDS), (1, 0));
    // The agent does not keep it and gives it back: the same message waits at the front of its queue, and the sheet says that it waits (it kept saying that the turn had it).
    hear(cx, &opened, 701, vec![gives_back(WORDS)]);
    let sheet = seen(cx, &opened);
    assert_eq!(deliveries(&sheet), [Delivery::Queued, Delivery::Acknowledged], "it waits again, and the Thread beside it is as it was");
    assert_eq!(sheet.counts, Counts { received: 1, queued: 1, ..Counts::default() });
    assert_eq!(rows_with(cx, &opened, 701, WORDS), (1, 1), "one message, and it waits");
    assert_eq!(rows_with(cx, &opened, 702, WORDS), (1, 0), "the Thread beside it has it once, in its turn");
    // The turn at work ends and the message begins its own turn: now it is received, once.
    hear(cx, &opened, 701, next_turn());
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Acknowledged]);
    assert_eq!(rows_with(cx, &opened, 701, WORDS), (1, 0));
    assert_eq!(said().len(), 2, "nothing was said again by any of this");
}

#[gpui_kit::test]
fn the_same_words_said_again_while_a_reply_is_in_the_turn_are_a_message_of_their_own_and_the_reply_is_the_one_that_goes_back(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[thread("work", 701, "Codex", "same", "s-busy"), thread("work", 702, "Claude Code", "same", "s-idle")]);
    hear(cx, &opened, 701, at_work());
    open_for_tabs(cx, &opened, &[701, 702]);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::Heard);
    hear(cx, &opened, 701, vec![waits(WORDS), Event::Started]);
    hear(cx, &opened, 702, vec![user(WORDS)]);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Acknowledged], "the turn that goes on took the reply in");
    // The person says the same words in the Thread at work: a message that waits, and no row of the turn. Then the reply is given back.
    hear(cx, &opened, 701, vec![waits(WORDS)]);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Acknowledged], "the words of the person are no turn of the reply, and none of the reply's");
    hear(cx, &opened, 701, vec![gives_back(WORDS)]);
    assert_eq!(rows_with(cx, &opened, 701, WORDS), (2, 2), "two messages, and both wait");
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Queued, Delivery::Acknowledged], "the reply waits again, and it is the first of the two");
    // The turn at work ends: the reply begins its own turn, and the person's message is still the one that waits.
    hear(cx, &opened, 701, next_turn());
    assert_eq!(rows_with(cx, &opened, 701, WORDS), (2, 1));
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Acknowledged]);
}
