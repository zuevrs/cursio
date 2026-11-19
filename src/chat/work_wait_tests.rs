//! What a Thread tells of a message that waits for room under the limit on how many Threads work at once (`Event::WorkWait`): the numbers ride in one event, the end
//! of the wait carries none, and the log keeps them for as long as the wait stands and no longer.

use super::*;

fn read(json: &str) -> Event {
    serde_json::from_str(json).expect("an event of the wire")
}

fn told(event: &Event) -> String {
    serde_json::to_string(event).expect("an event is JSON")
}

#[test]
fn the_numbers_ride_in_one_event_and_the_end_of_the_wait_is_told_with_none() {
    let waiting = r#"{"t":"work_wait","wait":{"working":2,"limit":2}}"#;
    let event = read(waiting);
    assert!(matches!(&event, Event::WorkWait { wait: Some(WorkWait { working: 2, limit: 2 }) }), "{event:?}");
    assert_eq!(told(&event), waiting, "what a window reads of it is told again as it was");
    let over = r#"{"t":"work_wait"}"#;
    let event = read(over);
    assert!(matches!(&event, Event::WorkWait { wait: None }), "{event:?}");
    assert_eq!(told(&event), over, "the end of the wait has no numbers to tell");
}

#[test]
fn the_log_holds_the_wait_only_while_it_stands() {
    let mut log = ChatLog::default();
    assert_eq!(log.work_wait, None, "nothing waits for room in a Thread that was never held back");
    log.apply(Event::WorkWait { wait: Some(WorkWait { working: 3, limit: 2 }) });
    assert_eq!(log.work_wait, Some(WorkWait { working: 3, limit: 2 }));
    log.apply(Event::WorkWait { wait: Some(WorkWait { working: 2, limit: 2 }) });
    assert_eq!(log.work_wait, Some(WorkWait { working: 2, limit: 2 }), "a newer count takes the place of an older one");
    log.apply(Event::WorkWait { wait: None });
    assert_eq!(log.work_wait, None);
}

#[test]
fn the_turn_that_begins_and_a_replay_from_the_start_both_end_the_wait() {
    let mut log = ChatLog::default();
    log.apply(Event::WorkWait { wait: Some(WorkWait { working: 2, limit: 2 }) });
    log.apply(Event::Started);
    assert_eq!(log.work_wait, None, "a turn that is at work waits for nothing");
    log.apply(Event::WorkWait { wait: Some(WorkWait { working: 2, limit: 2 }) });
    log.apply(Event::Reset);
    assert_eq!(log.work_wait, None, "the replay of a Thread that is told again begins empty; the program tells the wait again where it still stands");
}
