//! The report of a helper that stopped, finished or failed (`Event::Report`, `Item::Report`, `build214` t1): one row of the log that has the helper's pane, name
//! and words, said in a dump as the note it replaced was, so that what waits for those words still finds them.

use super::*;
use crate::wire::AgentState;

fn report(pane: u32, name: &str, state: AgentState, said: &str) -> Event {
    Event::Report { pane, name: name.into(), state, said: said.into() }
}

fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

#[test]
fn a_report_is_one_row_with_the_pane_the_name_and_the_words_of_the_helper() {
    let log = told(vec![report(4, "builder", AgentState::Done, "Settings page written")]);
    assert_eq!(log.items.len(), 1);
    assert!(
        matches!(&log.items[0], Item::Report { pane: 4, name, state: AgentState::Done, said } if name == "builder" && said == "Settings page written"),
        "{:?}",
        log.items
    );
}

#[test]
fn a_dump_says_a_report_in_the_words_of_the_note_it_replaced() {
    // The e2e scripts and the scenes wait for `note: reviewer is done: ...` and `fixer failed: ...` in the dump of a Manager's Thread: a failure is still `(bad)`.
    let log = told(vec![
        report(4, "reviewer", AgentState::Done, "Permission granted; migration applied."),
        report(5, "fixer", AgentState::Error, "Build failed: missing semicolon in settings.rs"),
        report(6, "scout", AgentState::Waiting, ""),
    ]);
    let said = log.describe();
    for line in [
        "note: reviewer is done: \u{201c}Permission granted; migration applied.\u{201d}",
        "note (bad): fixer failed: Build failed: missing semicolon in settings.rs",
        "note: scout needs you",
    ] {
        assert!(said.iter().any(|told| told.contains(line)), "{line:?} is in {said:#?}");
    }
}
