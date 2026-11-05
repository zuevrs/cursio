//! The card of a hop stands once (`fix202_carry_shown_twice`, t2). A Thread that goes on with another agent has the card of the hop from the switch
//! (`Terminal::waits_with_pointer` puts it, before the agent says anything). An agent may say a note once it is up (one that takes no tools at an
//! address says so, and so do the notes of a start that skipped a server), and the echo of the person's first message, which carries the pointer, comes
//! after that note. The echo was compared with the LAST row only, found the note there, and put the card a second time: two cards for one hop.

use super::*;
use crate::handoff::{self, Where};

fn pointer(from: &str, file: &str) -> String {
    handoff::first_prompt(from, "/work/app", Where::File(std::path::Path::new(file)))
}

fn card(from: &str, file: &str) -> Item {
    Item::User { text: pointer(from, file), queued: false, files: Vec::new() }
}

/// The message that the engine echoes when the person's first words go with the pointer of a quiet switch.
fn echo(from: &str, file: &str, words: &str) -> Event {
    Event::User { text: format!("{}\n\n{words}", handoff::quiet_prelude(&pointer(from, file))), queued: false, files: Vec::new() }
}

fn up() -> Event {
    Event::Hello { who: "Beta".into(), cwd: "/work/app".into(), ready: true, session: None }
}

fn note(text: &str) -> Event {
    Event::Note { text: text.into(), bad: false }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn told(log: &mut ChatLog, events: Vec<Event>) {
    for event in events {
        log.apply(event);
    }
}

/// How many rows of the Thread are the pointer of a hop, which is what the window draws as a card.
fn cards(log: &ChatLog) -> usize {
    log.items.iter().filter(|item| matches!(item, Item::User { text, queued: false, .. } if handoff::carried_from(text).is_some())).count()
}

const NOTE: &str = "Beta does not take tools at an address, so Cursio cannot give it its tool that asks you with a card.";

#[test]
fn a_note_between_the_card_and_the_first_words_does_not_give_a_second_card() {
    let mut log = ChatLog::default();
    log.put(card("Alpha", "/data/handoffs/one.md"));
    told(&mut log, vec![up(), note(NOTE), echo("Alpha", "/data/handoffs/one.md", "and times three")]);
    assert_eq!(cards(&log), 1, "{:?}", log.items);
    assert!(matches!(log.items.last(), Some(Item::User { text, .. }) if text == "and times three"), "the person's words stand last: {:?}", log.items);
}

#[test]
fn several_notes_between_the_card_and_the_first_words_are_the_same() {
    let mut log = ChatLog::default();
    log.put(card("Alpha", "/data/handoffs/one.md"));
    told(&mut log, vec![up(), note("The first note."), note(NOTE), echo("Alpha", "/data/handoffs/one.md", "and times three")]);
    assert_eq!(cards(&log), 1, "{:?}", log.items);
}

#[test]
fn a_card_with_nothing_between_it_and_the_first_words_is_still_one_card() {
    let mut log = ChatLog::default();
    log.put(card("Alpha", "/data/handoffs/one.md"));
    told(&mut log, vec![up(), echo("Alpha", "/data/handoffs/one.md", "and times three")]);
    assert_eq!(cards(&log), 1, "{:?}", log.items);
}

#[test]
fn a_hop_that_was_not_carried_by_the_switch_still_gets_its_card_from_the_echo() {
    // A pane that went on before this build had no card of its own: the echo is the only place the card can come from.
    let mut log = ChatLog::default();
    told(&mut log, vec![up(), echo("Alpha", "/data/handoffs/one.md", "and times three")]);
    assert_eq!(cards(&log), 1, "{:?}", log.items);
    assert_eq!(log.items.len(), 2, "{:?}", log.items);
}

#[test]
fn the_next_hops_pointer_is_a_card_of_its_own_whatever_stands_between() {
    let mut log = ChatLog::default();
    log.put(card("Alpha", "/data/handoffs/one.md"));
    told(&mut log, vec![up(), note(NOTE), echo("Alpha", "/data/handoffs/one.md", "and times three"), said("Beta says 2.")]);
    assert_eq!(cards(&log), 1, "{:?}", log.items);
    log.put(card("Beta", "/data/handoffs/two.md"));
    told(&mut log, vec![up(), note(NOTE), echo("Beta", "/data/handoffs/two.md", "and one more thing"), said("Gamma says 3.")]);
    assert_eq!(cards(&log), 2, "two hops, two cards: {:?}", log.items);
}

#[test]
fn the_same_pointer_said_again_after_the_person_spoke_is_a_new_card() {
    // A, B, A: the way back names the same agent and may name the same file; what was said in between is what tells the hops apart.
    let mut log = ChatLog::default();
    log.put(card("Alpha", "/data/handoffs/one.md"));
    told(&mut log, vec![up(), note(NOTE), echo("Alpha", "/data/handoffs/one.md", "and times three"), said("Beta says 2.")]);
    log.put(card("Alpha", "/data/handoffs/one.md"));
    told(&mut log, vec![up(), note(NOTE), echo("Alpha", "/data/handoffs/one.md", "and one more thing")]);
    assert_eq!(cards(&log), 2, "{:?}", log.items);
}
