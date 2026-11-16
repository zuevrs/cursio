//! What the Thread's log makes of the word that the engine tells of the command whose row can have a Stop (`b2047`, the study `research105a_thread_work_rows_vs_all`, R33):
//! it is what was told last, and it goes with the turn and with a reset.

use super::*;
use crate::running::{Foreground, StopState};

fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn begun(id: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: "Run it".into(), kind: kind.into(), parent: None, agent: None, args: None }
}

#[test]
fn the_command_whose_row_has_a_stop_is_what_the_engine_last_told_and_goes_with_the_turn_and_with_a_reset() {
    let rows = vec![Foreground { call: "b1".into(), pid: 300, stop: StopState::Running }];
    let mut log = told(vec![begun("b1", "execute"), Event::Foreground { items: rows.clone() }]);
    assert_eq!(log.foreground, rows);
    log.apply(Event::Foreground { items: Vec::new() });
    assert!(log.foreground.is_empty(), "the engine tells that none can be stopped now");

    log.apply(Event::Foreground { items: rows.clone() });
    log.apply(Event::Done { how: How::Stopped, words: "stopped".into(), secs: 1 });
    assert!(log.foreground.is_empty(), "a turn that is over has no command at work");
    log.apply(Event::Foreground { items: rows });
    log.apply(Event::Reset);
    assert!(log.foreground.is_empty(), "a Thread that is begun again has none");
}
