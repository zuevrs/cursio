//! The refusal that a press of the window put in the Thread, taken back once what it refused is put right (`ChatLog::take_back_red_note`): that note and no other, and only where nothing but notes stand after
//! it. A note that something else came after, and every note of another kind or with other words, is part of what happened in the Thread and stays.

use super::*;

/// The notes of the Thread in order, each with whether it is red.
fn notes(log: &ChatLog) -> Vec<(&str, bool)> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, bad } => Some((text.as_str(), *bad)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_last_red_note_with_those_words_is_taken_and_no_other_note_is() {
    let mut log = ChatLog::default();
    log.say_here("ada.png is not there");
    log.say_plainly("ada.png is not there");
    log.say_here("the link was lost");
    log.say_here("ada.png is not there");
    let told = log.told;
    assert!(log.take_back_red_note("ada.png is not there"));
    assert_eq!(
        notes(&log),
        [("ada.png is not there", true), ("ada.png is not there", false), ("the link was lost", true)],
        "the last of the red notes that say it went, and nothing else with it"
    );
    assert!(log.told > told, "the rows that are drawn are told that one went");
    // The one before it goes next, though notes of other things stand after it.
    assert!(log.take_back_red_note("ada.png is not there"));
    assert_eq!(notes(&log), [("ada.png is not there", false), ("the link was lost", true)], "the quiet note that has the same words is no refusal, and stays");
    assert!(!log.take_back_red_note("ada.png is not there"), "none is left to take");
    assert!(!log.take_back_red_note("another.png is not there"), "words that no note says take nothing");
    assert_eq!(notes(&log), [("ada.png is not there", false), ("the link was lost", true)], "and nothing was touched");
}

#[test]
fn a_note_that_the_agent_spoke_after_is_history_and_stays() {
    let mut log = ChatLog::default();
    log.say_here("ada.png is not there");
    log.put(Item::Said("here is what I found".into()));
    log.say_here("the link was lost");
    let (rows, told) = (log.items.len(), log.told);
    assert!(!log.take_back_red_note("ada.png is not there"), "the Thread has gone on from it");
    assert_eq!((log.items.len(), log.told), (rows, told), "nothing was touched");
    // A note that only notes stand after is the end of what was said, and goes: the agent's words before it stay.
    assert!(log.take_back_red_note("the link was lost"));
    assert_eq!(notes(&log), [("ada.png is not there", true)]);
    assert!(matches!(&log.items[1], Item::Said(said) if said == "here is what I found"), "the agent's words are as they were");
}

#[test]
fn a_message_that_waits_stays_at_the_end_and_does_not_hold_a_note_back() {
    let mut log = ChatLog::default();
    log.put(Item::User { text: "go on".into(), queued: true, files: Vec::new() });
    log.say_here("ada.png is not there");
    assert!(matches!(log.items.last(), Some(Item::User { queued: true, .. })), "the note is written before the message that waits");
    assert!(log.take_back_red_note("ada.png is not there"), "a message that waits is no row of what happened after the note");
    assert_eq!(log.items.len(), 1);
    assert!(matches!(&log.items[0], Item::User { text, queued: true, .. } if text == "go on"), "and the message is as it was");
}
