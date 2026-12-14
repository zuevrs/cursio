//! The agent refuses a change that a press on a chip asked for, on a Thread in which nobody has written (`setting_notes::refused_setting`): the page stays the first screen, the refusal
//! is said once, and a press that is taken later takes the old refusal away. After the first message a refusal is part of what happened in the Thread and stays.

use super::setting_notes::{Called, Noted, WHAT_MODEL, refused_setting};
use super::*;
use crate::thread_states::{is_fresh, starts_quietly, state_of};

fn setting(id: &str, current: &str, values: &[&str]) -> Setting {
    Setting {
        id: id.into(),
        name: id.into(),
        category: id.into(),
        current: current.into(),
        choices: values.iter().map(|value| Choose { value: value.to_string(), name: value.to_uppercase(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    }
}

/// A Thread whose agent is up and has a model, and in which nothing was said: the first screen.
fn first_screen() -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
    log.apply(Event::Settings { items: vec![setting("model", "a", &["a", "b", "c"])] });
    log
}

fn refuse(log: &mut ChatLog, id: &str, value: &str) {
    log.apply(Event::Note { text: format!("{id} did not change to {value}: The model cannot be changed while this session has a plan open"), bad: true });
}

fn red_notes(log: &ChatLog) -> Vec<&str> {
    log.items.iter().filter_map(|item| match item {
        Item::Note { text, bad: true } => Some(text.as_str()),
        _ => None,
    }).collect()
}

fn model(title: &str) -> Called {
    Called { what: WHAT_MODEL, title: title.into() }
}

#[test]
fn only_the_refusal_of_a_change_is_read_as_one() {
    assert_eq!(refused_setting("model did not change to deep: no way"), Some("model"));
    assert_eq!(refused_setting("effort did not change to high-fast: no"), Some("effort"));
    for other in ["the agent ended (exit code 1)", "The service is busy", "model did not change to deep", "the model did not change to deep: no", " did not change to a: b"] {
        assert_eq!(refused_setting(other), None, "{other}");
    }
}

#[test]
fn a_refused_press_leaves_the_first_screen_where_it_was() {
    let mut log = first_screen();
    assert!(is_fresh(&log, &state_of(&log, None, false)));
    refuse(&mut log, "model", "b");
    assert_eq!(red_notes(&log).len(), 1, "the refusal is in the Thread, told: {:?}", log.items);
    assert!(is_fresh(&log, &state_of(&log, None, false)), "a refusal of a press does not end the empty room: {:?}", log.items);
}

#[test]
fn another_red_note_still_ends_the_first_screen_and_so_does_a_refusal_after_a_message() {
    let mut failed = first_screen();
    failed.apply(Event::Note { text: "it said no".into(), bad: true });
    assert!(!is_fresh(&failed, &state_of(&failed, None, false)));
    let mut both = first_screen();
    refuse(&mut both, "model", "b");
    both.apply(Event::Note { text: "it said no".into(), bad: true });
    assert!(!is_fresh(&both, &state_of(&both, None, false)), "a failure beside the refusal ends the room");
    let mut talked = first_screen();
    talked.apply(Event::User { text: "hello".into(), queued: false, files: Vec::new() });
    refuse(&mut talked, "model", "b");
    assert!(!is_fresh(&talked, &state_of(&talked, None, false)));
}

#[test]
fn a_start_that_is_still_quiet_stays_so_through_a_refusal() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: false, session: None });
    refuse(&mut log, "model", "b");
    assert!(starts_quietly(&log), "{:?}", log.items);
}

#[test]
fn the_same_refusal_said_again_stands_once() {
    let mut log = first_screen();
    refuse(&mut log, "model", "b");
    refuse(&mut log, "model", "b");
    assert_eq!(red_notes(&log).len(), 1, "{:?}", log.items);
    // A refusal of another setting does not take the first away.
    refuse(&mut log, "effort", "high");
    assert_eq!(red_notes(&log).len(), 2, "{:?}", log.items);
}

#[test]
fn a_press_that_is_taken_afterwards_takes_the_old_refusal_of_that_setting_away() {
    let mut log = first_screen();
    refuse(&mut log, "model", "b");
    refuse(&mut log, "effort", "high");
    let noted = log.note_setting("model", "c", &model("C"), Some("a"), false);
    assert_eq!(noted, Noted::TookAway, "the window is told that the Thread changed");
    assert_eq!(red_notes(&log).len(), 1, "only the refusal of the other setting is left: {:?}", log.items);
    // Nothing to take away the second time: nothing is told.
    assert_eq!(log.note_setting("model", "a", &model("A"), Some("c"), false), Noted::Nothing);
}

#[test]
fn after_the_first_message_a_later_press_leaves_the_refusals_that_happened_in_the_thread() {
    let mut log = first_screen();
    log.apply(Event::User { text: "hello".into(), queued: false, files: Vec::new() });
    refuse(&mut log, "model", "b");
    let before = log.items.len();
    log.note_setting("model", "c", &model("C"), Some("a"), false);
    assert_eq!(red_notes(&log).len(), 1, "{:?}", log.items);
    assert!(log.items.len() >= before, "the refusal is kept: {:?}", log.items);
    refuse(&mut log, "model", "b");
    assert_eq!(red_notes(&log).len(), 2, "said again after a message, it is said again: {:?}", log.items);
}
