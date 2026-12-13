//! The order of a start, read from plain events (`ChatLog::apply`) and the few facts of the pane: where a Thread is on its way (`StartPhase`), what the room is laid
//! over with, and where the field stands. No window is made; the two that read it (the room and the field) read the one value that these tests read.

use super::*;
use crate::chat::Event;

fn log(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn hello(ready: bool, session: Option<&str>) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "~/work".into(), ready, session: session.map(str::to_string) }
}

fn said(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn start(events: Vec<Event>, facts: &StartFacts) -> Start {
    Start::of(Some(&log(events)), facts)
}

#[test]
fn a_new_thread_opens_then_is_ready_and_its_field_leaves_the_middle_only_when_something_is_said() {
    let facts = StartFacts::default();
    let mut room = ChatLog::default();
    room.apply(hello(false, None));
    let opening = Start::of(Some(&room), &facts);
    assert_eq!(opening.phase, StartPhase::Opening);
    assert!(opening.field_in_middle && opening.room_is_alive && !opening.covers, "the room of a start has its field in the middle from the first frame: {opening:?}");
    room.apply(hello(true, Some("new-1")));
    let ready = Start::of(Some(&room), &facts);
    assert_eq!(ready.phase, StartPhase::Ready);
    assert!(ready.plain_fresh && ready.field_in_middle && ready.room_is_alive, "the field does not move when the agent is up: {ready:?}");
    room.apply(said("hello"));
    let talking = Start::of(Some(&room), &facts);
    assert_eq!(talking.phase, StartPhase::Ready);
    assert!(!talking.fresh && !talking.field_in_middle && !talking.room_is_alive && !talking.covers, "{talking:?}");
}

#[test]
fn a_session_that_is_asked_for_is_a_wait_from_the_first_frame_and_not_a_new_thread() {
    // The program says which session it asks for.
    let told = start(vec![hello(false, Some("old-1"))], &StartFacts::default());
    assert_eq!(told.phase, StartPhase::Loading);
    assert!(told.covers && told.hides_the_list() && !told.field_in_middle && !told.room_is_alive, "{told:?}");
    // The pane knows it before the program has said a word.
    let knows = StartFacts { asks_for_a_session: true, ..StartFacts::default() };
    let unheard = start(vec![hello(false, None)], &knows);
    assert_eq!(unheard.state, State::Loading { waiting: None });
    assert_eq!(unheard.phase, StartPhase::Loading);
    assert!(!unheard.field_in_middle, "the field is not in the middle for the moments before the program says which session: {unheard:?}");
    // Once the agent is up in it with nothing in it, the field stays at the foot where it stood.
    let went_back = StartFacts { went_back: true, ..StartFacts::default() };
    let loaded = start(vec![hello(false, Some("old-1")), hello(true, Some("old-1")), Event::Resumed { loaded: true, told: 3 }], &went_back);
    assert_eq!(loaded.phase, StartPhase::Ready);
    assert!(loaded.plain_fresh && !loaded.field_in_middle, "{loaded:?}");
}

#[test]
fn a_session_that_loaded_and_told_nothing_waits_for_the_look_and_then_is_what_it_is() {
    let events = || vec![hello(false, Some("old-1")), hello(true, Some("old-1")), Event::Resumed { loaded: true, told: 0 }];
    let looking = start(events(), &StartFacts { looking: true, ..StartFacts::default() });
    assert_eq!((looking.phase, &looking.state), (StartPhase::Loading, &State::Loading { waiting: None }));
    let kept = start(events(), &StartFacts { content: Some(true), ..StartFacts::default() });
    assert_eq!((kept.phase, &kept.state), (StartPhase::Ready, &State::Silent { only_resumed: false }));
    assert!(kept.covers && !kept.hides_the_list(), "{kept:?}");
    let empty = start(events(), &StartFacts { content: Some(false), ..StartFacts::default() });
    assert_eq!(empty.state, State::Plain);
    assert!(empty.plain_fresh, "a session with nothing in it is the plain room: {empty:?}");
    // The plain room of a Thread that went back to a session has its field at the foot (`field_wants_middle`).
    assert!(empty.field_in_middle);
    let back = start(events(), &StartFacts { content: Some(false), went_back: true, ..StartFacts::default() });
    assert!(!back.field_in_middle, "{back:?}");
}

#[test]
fn a_session_that_would_not_open_fails_and_a_program_that_is_gone_ends() {
    let facts = StartFacts { ended: Some(Ended::stopped(Some(1))), ..StartFacts::default() };
    let failed = start(vec![hello(false, Some("old-1")), Event::Note { text: "no session: nope".into(), bad: true }, Event::Over], &facts);
    assert_eq!(failed.phase, StartPhase::Failed);
    assert!(failed.covers && failed.hides_the_list() && !failed.field_in_middle, "{failed:?}");
    let gone = start(vec![hello(true, None), Event::Over], &facts);
    assert_eq!(gone.phase, StartPhase::Ended);
    assert!(!gone.covers && !gone.hides_the_list() && !gone.field_in_middle, "an ended Thread keeps its rows and has a band: {gone:?}");
    let missing = StartFacts { ended: Some(Ended { code: None, why: Why::NotInstalled }), ..StartFacts::default() };
    let none = start(vec![hello(false, None)], &missing);
    assert_eq!(none.phase, StartPhase::Ended);
    assert!(none.covers && none.hides_the_list() && !none.field_in_middle, "a program that is not there has a card of its own: {none:?}");
}

#[test]
fn a_thread_that_began_anew_has_its_field_at_the_foot_from_its_first_frame() {
    let facts = StartFacts { began_anew: true, ..StartFacts::default() };
    let opening = start(vec![hello(false, None)], &facts);
    assert_eq!(opening.phase, StartPhase::Opening);
    assert!(!opening.field_in_middle && !opening.room_is_alive, "{opening:?}");
    let up = start(vec![hello(false, None), hello(true, Some("new-1"))], &facts);
    assert_eq!((up.phase, &up.state), (StartPhase::Ready, &State::Anew));
    assert!(!up.field_in_middle && !up.plain_fresh, "{up:?}");
}

/// Every way that up to three of these can follow each other, with every combination of what the pane knows.
#[test]
fn whatever_the_events_a_wait_or_a_failure_never_has_the_field_in_the_middle() {
    let event = |at: usize| match at {
        0 => Event::Reset,
        1 => hello(false, None),
        2 => hello(false, Some("old-1")),
        3 => hello(true, None),
        4 => hello(true, Some("old-1")),
        5 => Event::Resumed { loaded: true, told: 0 },
        6 => Event::Note { text: "no session: nope".into(), bad: true },
        _ => Event::Over,
    };
    let ends = [None, Some(Ended::stopped(Some(0))), Some(Ended { code: None, why: Why::NotInstalled })];
    let mut tried = 0;
    for len in 1..=3usize {
        for code in 0..8usize.pow(len as u32) {
            let room = log((0..len).map(|at| event(code / 8usize.pow(at as u32) % 8)).collect());
            for bits in 0..16u32 {
                for content in [None, Some(false), Some(true)] {
                    for ended in &ends {
                        let facts = StartFacts {
                            content,
                            looking: bits & 1 != 0,
                            began_anew: bits & 2 != 0,
                            asks_for_a_session: bits & 4 != 0,
                            went_back: bits & 8 != 0,
                            ended: ended.clone(),
                        };
                        let read = Start::of(Some(&room), &facts);
                        tried += 1;
                        assert!(!(read.field_in_middle && read.hides_the_list()), "events {code} of {len}, {facts:?}: {read:?}");
                        assert!(!read.hides_the_list() || read.covers, "events {code} of {len}, {facts:?}: {read:?}");
                        assert_eq!(read.phase == StartPhase::Failed, matches!(read.state, State::Failed { .. }), "{read:?}");
                    }
                }
            }
        }
    }
    assert!(tried > 50_000, "{tried}");
}
