//! The words of a failure that says a session cannot be opened in this Thread and that a new tab opens it (`fix172` t2b), and how the window knows them: the two
//! refusals of omp's bridge that a new tab mends have them, and no other failure is taken for them.

use super::*;
use crate::acp::omp_rpc::{SESSION_BY_ITS_ID, SESSION_OF_ANOTHER_FOLDER};

/// The note that the engine makes of an answer of the agent to a session that was asked for in a Thread that is up (`engine/swap.rs`).
fn note(why: &str) -> String {
    format!("Could not open that session: {why}")
}

#[test]
fn both_refusals_of_the_bridge_that_a_new_tab_mends_are_known() {
    assert!(is_new_tab_note(&note(SESSION_OF_ANOTHER_FOLDER)));
    assert!(is_new_tab_note(&note(SESSION_BY_ITS_ID)));
}

#[test]
fn a_red_note_is_replaced_in_its_place_by_a_plain_note_of_the_window_that_stays() {
    // `fix198` t2: the window opened the tab by itself, and one quiet line stands where the refusal stood.
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: None });
    log.apply(Event::Note { text: note(SESSION_OF_ANOTHER_FOLDER), bad: true });
    log.apply(Event::Note { text: "no session: omp does not have the session 019a".into(), bad: true });
    let red = log.items.iter().position(|item| matches!(item, Item::Note { text, bad: true } if is_new_tab_note(text))).expect("the refusal is a note");
    let (rows, told) = (log.items.len(), log.told);
    assert!(log.replace_red_note(red, "Opened in a new tab: Mend the link (proj)"));
    assert_eq!(log.items.len(), rows, "no row came and none went");
    assert!(matches!(&log.items[red], Item::Note { text, bad: false } if text == "Opened in a new tab: Mend the link (proj)"), "it is a plain note now");
    assert!(matches!(&log.items[red + 1], Item::Note { bad: true, .. }), "the note after it is as it was");
    assert!(log.told > told, "the rows that are drawn are told that one changed");
    // The agent comes up: a quiet note that it told goes, and the note that the window put stays.
    log.apply(Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
    assert!(log.items.iter().any(|item| matches!(item, Item::Note { text, bad: false } if text.starts_with("Opened in a new tab"))), "the line stays");
}

#[test]
fn a_place_that_is_no_red_note_is_left_as_it_is() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
    log.say_plainly("a quiet note");
    log.say_here(&note(SESSION_OF_ANOTHER_FOLDER));
    let (rows, told) = (log.items.len(), log.told);
    let quiet = log.items.iter().position(|item| matches!(item, Item::Note { bad: false, .. })).expect("a quiet note");
    assert!(!log.replace_red_note(quiet, "words"), "a quiet note is not replaced");
    assert!(!log.replace_red_note(rows, "words"), "a place past the end is no note");
    assert!(!log.replace_red_note(usize::MAX, "words"));
    assert_eq!((log.items.len(), log.told), (rows, told), "nothing was touched");
}

#[test]
fn a_failure_that_names_no_way_is_not_taken_for_them() {
    for why in ["omp cancelled the switch to that session", "omp could not switch to that session", "Session not found", ""] {
        assert!(!is_new_tab_note(&note(why)), "{why:?}");
    }
    // The words of a refusal on their own, or after another beginning, are no note of that kind.
    assert!(!is_new_tab_note(SESSION_OF_ANOTHER_FOLDER));
    assert!(!is_new_tab_note("no session: omp does not have the session 019a"));
    assert!(!is_new_tab_note(&instruction_note(&["AGENTS.md".to_string()], 0)));
}
