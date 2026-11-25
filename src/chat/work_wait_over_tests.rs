//! What a Thread tells of a message that waits for room (`Event::WorkWait`) when the program that held it back is gone (`Event::Over`): nobody is left to begin the turn, so
//! the note over the Queue that says what it waits for is no longer so.

use super::*;

#[test]
fn a_program_that_is_gone_holds_no_message_back_for_room() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "A".into(), cwd: "/".into(), ready: true, session: Some("s1".into()) });
    log.apply(Event::User { text: "go".into(), queued: true, files: Vec::new() });
    log.apply(Event::WorkWait { wait: Some(WorkWait { working: 2, limit: 2 }) });
    assert_eq!(log.work_wait, Some(WorkWait { working: 2, limit: 2 }), "the message waits while the program is there");
    log.apply(Event::Over);
    assert!(log.over, "the program is gone");
    assert_eq!(log.work_wait, None, "no turn will begin when a Thread has ended, so nothing waits for room any more");
}
