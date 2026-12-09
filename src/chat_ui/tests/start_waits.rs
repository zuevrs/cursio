//! What the line over the rows says of a long start once it has gone on for a few seconds (`Facts::start_waits`, `VendorAcpQuirks::start_waits_for`): a person who switches
//! to Hermes Agent with the rows of the old Thread above sees this line and not the card of an empty Thread, and a count alone does not say what it counts.

use crate::chat::{ChatLog, Event};
use crate::chat_ui::live_line::{START_SAYS_FROM, start_facts};
use std::time::Duration;

fn on_its_way(who: &str) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Reset);
    log.apply(Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None });
    log
}

fn said_at(log: &ChatLog, age: Duration) -> Option<String> {
    start_facts(log, false, false, None).expect("a start").began_ago(age).doing
}

#[test]
fn a_start_of_hermes_says_what_it_waits_for_from_the_fifth_second_and_before_it_only_that_it_starts() {
    let log = on_its_way("Hermes Agent");
    let almost = START_SAYS_FROM - Duration::from_millis(1);
    assert_eq!(said_at(&log, almost).as_deref(), Some("Starting Hermes Agent\u{2026}"), "a start that is over in a few seconds is not told what it waited for");
    assert_eq!(said_at(&log, START_SAYS_FROM).as_deref(), Some("Starting Hermes Agent\u{2026} waiting for its background service to start"));
    assert_eq!(said_at(&log, Duration::from_secs(46)).as_deref(), Some("Starting Hermes Agent\u{2026} waiting for its background service to start"), "and it goes on saying it");
}

#[test]
fn the_words_keep_the_verb_of_the_line_so_that_nothing_rolls_in_when_they_come() {
    let log = on_its_way("Hermes Agent");
    let doing = said_at(&log, Duration::from_secs(12)).expect("words");
    assert_eq!(doing.split_once(' ').map(|(verb, _)| verb), Some("Starting"), "{doing}");
}

#[test]
fn an_agent_whose_card_does_not_know_what_its_start_waits_for_says_only_that_it_starts() {
    for who in ["Claude Code", "Codex", "omp", "Devin"] {
        let log = on_its_way(who);
        assert_eq!(said_at(&log, Duration::from_secs(40)).as_deref(), Some(format!("Starting {who}\u{2026}").as_str()), "{who}");
    }
}

#[test]
fn the_install_of_an_adapter_keeps_its_own_words_and_its_own_count() {
    let mut log = on_its_way("Hermes Agent");
    log.apply(Event::Preparing { who: "Hermes Agent".into(), secs: 12 });
    let doing = said_at(&log, Duration::from_secs(30)).expect("words");
    assert!(doing.starts_with("Getting Hermes Agent ready"), "{doing}");
    assert!(!doing.contains("background service"), "{doing}");
}
