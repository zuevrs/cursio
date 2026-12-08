//! The second start of dsh over its SDK, after a Stop, as the Thread tells it: that dsh starts again and that what is typed waits for it; and, where the new server does not open within what a first start of dsh is
//! given (the card's two minutes), that it did not, and what the person can do. The engine of the Thread, the bridge and a stand-in for the server are joined as in the program (`DshWired`); the clock is the
//! engine's own, stepped by `Talk::later`; no real dsh runs.

use super::*;

const STARTS_AGAIN: &str = "dsh starts again after the Stop; what you type waits until it is open";

/// The Thread at work on its first message (`go`) and stopped, where `next` is the server that the new process has.
fn stopped_with(next: Server) -> (DshWired, Vec<chat::Event>) {
    let mut wired = DshWired::start(Server::new()).then(next);
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.heard();
    wired.says(chat::Input::Cancel);
    let told = wired.heard();
    (wired, told)
}

fn failures(told: &[chat::Event]) -> Vec<String> {
    notes(told).into_iter().filter(|(_, bad)| *bad).map(|(text, _)| text).collect()
}

fn tell_that_it_is_still_waiting(wired: &mut DshWired, after: u64) -> Vec<String> {
    wired.talk.later(Duration::from_secs(after));
    wired.talk.ev(Ev::Tick);
    failures(&wired.heard())
}

#[test]
fn a_stop_says_that_dsh_starts_again_and_a_start_that_is_quick_is_counted_no_longer() {
    let (wired, told) = stopped_with(Server::new());
    assert_eq!(said_notes(&told).iter().filter(|note| *note == STARTS_AGAIN).count(), 1, "said once, in the Thread: {told:?}");
    assert!(!wired.talk.engine.is_restarting(), "the new server was open at once, so no wait is counted any more");
}

#[test]
fn a_new_process_that_does_not_open_is_told_once_when_it_is_past_what_a_first_start_is_given() {
    let (mut wired, told) = stopped_with(Server::new().answer("initialize", Reply::Silence));
    assert_eq!(said_notes(&told).iter().filter(|note| *note == STARTS_AGAIN).count(), 1, "{told:?}");
    assert!(wired.talk.engine.is_restarting(), "the new server has not answered, and the wait is counted");
    assert!(tell_that_it_is_still_waiting(&mut wired, 100).is_empty(), "nothing is said inside the card's two minutes");
    let late = tell_that_it_is_still_waiting(&mut wired, 25);
    assert_eq!(late.len(), 1, "one note when it is past: {late:?}");
    assert!(late[0].contains("dsh did not open again within 2m after the Stop"), "{}", late[0]);
    assert!(late[0].contains("A message that waits for it goes when it opens, and Stop gives it up"), "what the person can do: {}", late[0]);
    assert!(!wired.talk.engine.is_restarting(), "said once, and counted no longer");
    assert!(tell_that_it_is_still_waiting(&mut wired, 30).is_empty(), "and not said again");
}

#[test]
fn a_second_stop_while_the_new_process_opens_does_not_say_it_again_and_the_wait_goes_on() {
    let (mut wired, _) = stopped_with(Server::new().answer("initialize", Reply::Silence));
    wired.says(chat::Input::Cancel);
    let told = wired.heard();
    assert!(!said_notes(&told).iter().any(|note| note == STARTS_AGAIN), "no second process began, so no second start is said: {told:?}");
    assert!(wired.talk.engine.is_restarting());
}

#[test]
fn a_server_that_opens_late_or_refuses_to_take_the_session_back_ends_the_counting() {
    let (mut wired, _) = stopped_with(Server::new().answer("initialize", Reply::Silence));
    wired.server_says(&json!({"jsonrpc": "2.0", "id": 1, "result": {}}).to_string());
    assert!(!wired.talk.engine.is_restarting(), "the server answered, and the session was taken back");
    assert!(tell_that_it_is_still_waiting(&mut wired, 200).is_empty(), "nothing is said of a start that came");

    let gone = Server::new().answer("session/resume", Reply::Failure(-32000, "no such session"));
    let (wired, _) = stopped_with(gone);
    assert!(!wired.talk.engine.is_restarting(), "a session that could not be taken back was said by its own words (`stop.rs`), and the wait is over");
}

#[test]
fn a_process_that_ends_while_the_new_one_opens_is_not_counted_any_more() {
    let (mut wired, _) = stopped_with(Server::new().answer("initialize", Reply::Silence));
    wired.talk.ev(Ev::Gone(Some(1)));
    assert!(!wired.talk.engine.is_restarting());
}
