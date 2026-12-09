//! The line that says what started a Thread that an Automation's run made (`strip::started_by_words`): a sentence of its own for each trigger, and nothing for a person's own start or
//! for a word that is not known. How the sentences are spelled is not pinned here; where the line is drawn is `strip::stands`, and the window's side, which run began which pane, is
//! `runs/started_by_tests.rs`.

use crate::chat_ui::strip::{Stands, StripItem, stands, started_by_words, started_item};
use crate::gitops::PrEvent;
use crate::scheduler::github::why_of;

#[test]
fn each_trigger_of_an_automation_has_a_sentence_of_its_own() {
    let whys: Vec<String> = ["schedule", "file_changed", "agent_done", "agent_failed"]
        .iter()
        .map(|why| why.to_string())
        .chain([PrEvent::Opened, PrEvent::ReviewRequested, PrEvent::ChecksFailed].into_iter().map(|event| why_of(event, 12)))
        .collect();
    let said: Vec<String> = whys.iter().map(|why| started_by_words(why).unwrap_or_else(|| panic!("{why:?} has no sentence"))).collect();
    for (at, words) in said.iter().enumerate() {
        assert!(!words.trim().is_empty() && !words.contains('\n'), "one line: {words:?}");
        for other in &said[at + 1..] {
            assert_ne!(words, other, "two triggers say the same thing");
        }
    }
    for words in &said[4..] {
        assert!(words.contains("12"), "a pull request is told by its number: {words:?}");
    }
    assert_eq!(started_by_words("catch-up"), started_by_words("schedule"), "a run that came late was still started by its time");
}

#[test]
fn a_start_by_hand_and_a_word_that_is_not_known_say_nothing() {
    for why in ["manual", "github", "", "something_new"] {
        assert_eq!(started_by_words(why), None, "{why:?}");
    }
    assert_eq!(started_item(None), None, "a Thread that no run began has no line");
    assert_eq!(started_item(Some("manual")), None);
    assert_eq!(started_item(Some("agent_done")), started_by_words("agent_done").map(StripItem::StartedBy));
    assert_eq!(started_item(Some("agent_failed")), started_by_words("agent_failed").map(StripItem::StartedBy));
}

#[test]
fn the_line_stands_in_the_strip_under_the_field_and_not_in_the_foot_row() {
    assert_eq!(stands(&StripItem::StartedBy("a line".to_string())), Stands::Strip);
}
