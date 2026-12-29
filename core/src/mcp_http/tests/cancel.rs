//! A client that gives a call up on ANOTHER connection (build90 q2). dsh cancels a call that has run past its 60 seconds with
//! `notifications/cancelled` on a connection of its own, naming the call by its number, and does NOT close the connection that the call waits
//! on. So the door must take the call back when that notice comes, and only that call, and only when the number is the number of a call that is
//! being worked on. The one that waits here is a question to a person, which is the call that waits the longest.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::kit::{connect, door, post, read_answer, request, usual, wait_for};
use crate::mcp::Cancel;
use crate::mcp::ask::{Asker, Question, Said};
use crate::mcp_http::{Door, Wish};

/// An asker that waits until the call is taken back, and says that it was.
#[derive(Debug, Default)]
struct Waits {
    began: AtomicBool,
    taken_back: AtomicBool,
}

impl Asker for Waits {
    fn ask(&self, _: &[Question], cancel: &Cancel, _: Option<Duration>) -> Result<Said, String> {
        self.began.store(true, Ordering::SeqCst);
        let began = Instant::now();
        while !cancel.load(Ordering::SeqCst) && began.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.taken_back.store(cancel.load(Ordering::SeqCst), Ordering::SeqCst);
        Err("cancelled".to_string())
    }
}

fn question() -> Value {
    json!({"questions": [{"id": "colour", "question": "Which colour?", "options": [{"label": "Green"}, {"label": "Red"}]}]})
}

fn waiting_door() -> Option<(Door, Arc<Waits>)> {
    let waits = Arc::new(Waits::default());
    let asker: Arc<dyn Asker> = waits.clone();
    door(Wish { args: vec!["--panes".to_string()], pane: None, asker: Some(asker) }).map(|(door, _)| (door, waits))
}

/// A call of the question tool on a connection of its own, which the test reads the end of later: the number of the call is the one given.
fn call_as(door: &Door, id: Value) -> std::thread::JoinHandle<super::kit::Said> {
    let message = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "ask_user_question", "arguments": question()}});
    let (address, headers) = (door.address(), usual(door));
    std::thread::spawn(move || {
        let mut stream = std::net::TcpStream::connect(address).expect("the door is there");
        std::io::Write::write_all(&mut stream, &request("POST", "/mcp", &headers, &message.to_string())).unwrap();
        read_answer(&mut stream)
    })
}

/// What dsh sends: a notice with no answer, naming the call by the number that it put in the call.
fn cancels(door: &Door, request_id: Value) -> u16 {
    post(door, &json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": request_id, "reason": "timeout"}})).status
}

#[test]
fn a_call_that_waits_on_one_connection_is_taken_back_at_once_by_a_notice_on_another() {
    let Some((door, waits)) = waiting_door() else { return };
    let call = call_as(&door, json!(7));
    wait_for("the call to wait", || waits.began.load(Ordering::SeqCst));
    let at = Instant::now();
    assert_eq!(cancels(&door, json!(7)), 202, "a notice has no answer to give");
    wait_for("the call to be taken back", || waits.taken_back.load(Ordering::SeqCst));
    // The door looks at its calls every tenth of a second, and the notice raises the flag itself: far under the minute that dsh gives a call.
    assert!(at.elapsed() < crate::testkit::slack_below(Duration::from_secs(2), Duration::from_secs(60)), "the call was taken back after {:?}", at.elapsed());
    call.join().expect("the connection of the call ends");
    // The connection that the notice came on is gone, and so is the call: a second connection is served as before.
    assert_eq!(post(&door, &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})).status, 200);
}

#[test]
fn a_notice_that_names_a_call_that_is_not_working_is_ignored_and_the_call_that_is_goes_on() {
    let Some((door, waits)) = waiting_door() else { return };
    let call = call_as(&door, json!(7));
    wait_for("the call to wait", || waits.began.load(Ordering::SeqCst));
    // Another number, the same number as a word (the call's number is a number: the two are not the same call), nothing, a list, an object, and a
    // notice that names nothing at all.
    for wrong in [json!(8), json!("7"), json!(null), json!([7]), json!({"id": 7}), json!(7.5), json!(-7)] {
        assert_eq!(cancels(&door, wrong.clone()), 202, "{wrong}");
    }
    assert_eq!(post(&door, &json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"reason": "timeout"}})).status, 202);
    assert_eq!(post(&door, &json!({"jsonrpc": "2.0", "method": "notifications/cancelled"})).status, 202);
    // The door looks at its calls every tenth of a second: give it a few before it is said that nothing happened.
    std::thread::sleep(Duration::from_millis(400));
    assert!(!waits.taken_back.load(Ordering::SeqCst), "a call was taken back by a notice that did not name it");
    assert_eq!(cancels(&door, json!(7)), 202);
    wait_for("the call to be taken back", || waits.taken_back.load(Ordering::SeqCst));
    call.join().expect("the connection of the call ends");
}

#[test]
fn a_call_that_was_given_a_word_for_its_number_is_taken_back_by_the_same_word() {
    let Some((door, waits)) = waiting_door() else { return };
    let call = call_as(&door, json!("dsh-3"));
    wait_for("the call to wait", || waits.began.load(Ordering::SeqCst));
    assert_eq!(cancels(&door, json!(3)), 202);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!waits.taken_back.load(Ordering::SeqCst));
    assert_eq!(cancels(&door, json!("dsh-3")), 202);
    wait_for("the call to be taken back", || waits.taken_back.load(Ordering::SeqCst));
    call.join().expect("the connection of the call ends");
}

#[test]
fn a_late_notice_for_a_call_that_has_ended_takes_back_nothing_of_the_call_that_came_after_it_under_another_number() {
    let Some((door, waits)) = waiting_door() else { return };
    let first = call_as(&door, json!(1));
    wait_for("the first call to wait", || waits.began.load(Ordering::SeqCst));
    assert_eq!(cancels(&door, json!(1)), 202);
    wait_for("the first call to be taken back", || waits.taken_back.load(Ordering::SeqCst));
    first.join().expect("ends");
    waits.began.store(false, Ordering::SeqCst);
    waits.taken_back.store(false, Ordering::SeqCst);
    let second = call_as(&door, json!(2));
    wait_for("the second call to wait", || waits.began.load(Ordering::SeqCst));
    // dsh's notice for the first call comes a second time (it sends one when its own timer ends and one more when it is told to stop).
    assert_eq!(cancels(&door, json!(1)), 202);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!waits.taken_back.load(Ordering::SeqCst), "the second call was taken back by a notice of the first");
    assert_eq!(cancels(&door, json!(2)), 202);
    wait_for("the second call to be taken back", || waits.taken_back.load(Ordering::SeqCst));
    second.join().expect("ends");
}

#[test]
fn a_connection_that_is_hung_up_takes_the_call_back_too_without_a_notice() {
    let Some((door, waits)) = waiting_door() else { return };
    let message = json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "ask_user_question", "arguments": question()}});
    let mut stream = connect(&door);
    std::io::Write::write_all(&mut stream, &request("POST", "/mcp", &usual(&door), &message.to_string())).unwrap();
    wait_for("the call to wait", || waits.began.load(Ordering::SeqCst));
    drop(stream);
    wait_for("the call to be taken back", || waits.taken_back.load(Ordering::SeqCst));
}
