//! What tells the Thread of a helper from the Thread of a person (b2070), as data with no window: the first prompt that carries the mark of an agent opens the Thread as a
//! helper's, and each answer that ends well after a prompt of that agent says where it went. `window_tests::helper_intro` draws both.

use crate::chat::{How, Item};
use crate::chat_ui::helper_intro::{brief_words, delivered_to, delivered_words, helper_of_words, manager_of, opens, sender_name};

fn from_agent(text: &str, name: &str) -> Item {
    Item::User { text: crate::control::tagged(text, Some(2), Some(name)), queued: false, files: Vec::new() }
}

fn person(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn waiting(text: &str) -> Item {
    Item::User { text: crate::control::tagged(text, Some(2), Some("Claude Code")), queued: true, files: Vec::new() }
}

fn footer(how: How) -> Item {
    Item::Footer { how, words: String::new(), secs: 3 }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

#[test]
fn a_thread_whose_first_prompt_carries_the_mark_of_an_agent_is_a_helpers() {
    let items = [from_agent("Read the parser", "Claude Code"), said("Done."), footer(How::Fine)];
    assert_eq!(manager_of(&items), Some((0, "Claude Code".to_string())));
    assert!(opens(&items, 0));
    assert!(!opens(&items, 1));
}

#[test]
fn a_thread_that_a_person_began_is_never_a_helpers_whoever_writes_later() {
    let items = [person("Fix the parser"), said("Done."), footer(How::Fine), from_agent("Now the tests", "Claude Code"), said("Done."), footer(How::Fine)];
    assert_eq!(manager_of(&items), None, "the first prompt decides: the Thread was a person's before an agent wrote to it");
    assert!(!opens(&items, 3));
    assert_eq!(delivered_to(&items, 5), Some("Claude Code".to_string()), "the answer to a prompt of an agent is still delivered to that agent");
    assert_eq!(delivered_to(&items, 2), None);
}

#[test]
fn a_message_that_waits_is_not_the_beginning() {
    let items = [waiting("later"), from_agent("Read the parser", "Codex"), said("x"), footer(How::Fine)];
    assert_eq!(manager_of(&items), Some((1, "Codex".to_string())), "what waits has not been said yet");
}

#[test]
fn an_agent_with_no_name_is_its_pane() {
    let items = [Item::User { text: crate::control::tagged("Read the parser", Some(4), None), queued: false, files: Vec::new() }];
    assert_eq!(manager_of(&items), Some((0, "pane 4".to_string())));
    let sender = crate::control::untagged("[cursio: from pane 4] x").expect("a mark with no name");
    assert_eq!(sender_name(&sender), "pane 4");
}

#[test]
fn an_answer_is_delivered_when_its_turn_ended_well_and_its_prompt_was_an_agents() {
    let items = [from_agent("Read the parser", "Claude Code"), said("Done."), footer(How::Fine), from_agent("And the lexer", "Claude Code"), said("Done."), footer(How::Failed)];
    assert_eq!(delivered_to(&items, 2), Some("Claude Code".to_string()));
    assert_eq!(delivered_to(&items, 5), None, "a turn that failed delivered nothing");
    assert_eq!(delivered_to(&items, 1), None, "only the end of a turn is asked");
    assert_eq!(delivered_to(&items, 9), None, "a place that is not there");
}

#[test]
fn a_turn_that_was_asked_by_the_person_in_a_helpers_thread_is_not_delivered_to_anyone() {
    let items = [from_agent("Read the parser", "Claude Code"), said("Done."), footer(How::Fine), person("Thanks, and the lexer?"), said("Done."), footer(How::Fine)];
    assert_eq!(delivered_to(&items, 2), Some("Claude Code".to_string()));
    assert_eq!(delivered_to(&items, 5), None, "the person asked it, and it is his answer");
}

#[test]
fn the_words_of_the_opening_and_of_the_end_of_an_answer_are_these() {
    assert_eq!(helper_of_words(), "Helper of", "the name follows as a chip of its own");
    assert_eq!(brief_words("Claude Code"), "Brief from Claude Code");
    assert_eq!(delivered_words("Claude Code", Some("14:02")), "Delivered to Claude Code \u{b7} 14:02");
    assert_eq!(delivered_words("Claude Code", None), "Delivered to Claude Code");
    assert_eq!(delivered_words("Claude Code", Some("")), "Delivered to Claude Code", "a time that is not known is not said");
}
