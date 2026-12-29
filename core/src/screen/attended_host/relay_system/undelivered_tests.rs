//! What the door does when the program that asked is gone before the answer is written: the step was carried out all the same, and the next answer to the Thread says so. And
//! what the program's own side says of a call that was said and not answered, apart from one that never reached the door.

use super::*;
use crate::screen::attended_host::relay::Seats;
use crate::screen::attended_host::station::tests::{scene, window};
use crate::screen::attended_host::tests::{THREAD, said};
use crate::screen::attended_ui as ui;
use crate::screen::attended_ui::Controller as _;
use crate::testkit::scratch::Scratch;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};

/// The program of the pane of the Thread under test.
struct Pane(u32);

impl Seats for Pane {
    fn thread_at(&self, pid: u32) -> Option<String> {
        (pid == self.0).then(|| THREAD.to_string())
    }
}

/// What a program that was stopped before it read its answer is to the door: nothing can be written to it.
struct Closed;

impl io::Write for Closed {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn told(answer: &str) -> (Value, bool) {
    said(&serde_json::from_str(answer.trim()).unwrap_or_else(|error| panic!("{error}: {answer:?}")))
}

const LOOK: &str = "{\"op\":\"preview\"}";

/// The relay over a scene in which the person said Go for the Thread and the right to work the window, with this program as the program of its pane, and a press of Save that
/// is ready to be made.
fn working() -> (crate::screen::attended_host::station::tests::Scene, Arc<Relay>, String) {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    let relay = Relay::new(scene.station.clone(), Arc::new(System), Arc::new(Pane(std::process::id())));
    let (looked, was_error) = told(&relay.answer(Some(std::process::id()), LOOK));
    assert!(!was_error, "{looked}");
    let save = looked["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("Save").clone();
    let press = json!({ "op": "act", "frame": looked["tree"]["frame"].clone(), "selector": { "id": save["id"] }, "action": { "kind": "press" } });
    (scene, relay, press.to_string())
}

#[test]
fn an_answer_that_cannot_be_written_to_the_program_that_asked_is_kept_for_the_next_one() {
    let (scene, relay, press) = working();
    let me = Some(std::process::id());
    deliver(&relay, &mut Closed, relay.answer_for(me, &press));
    assert_eq!(scene.machine.asked.locked().iter().filter(|request| request["op"] == "act").count(), 1, "the step was carried out all the same");

    let (next, was_error) = told(&relay.answer(me, LOOK));
    assert!(!was_error, "{next}");
    let calls = next["evidence"]["earlier"]["calls"].as_array().cloned().unwrap_or_default();
    assert_eq!(calls.len(), 1, "{next}");
    assert_eq!((calls[0]["call"]["op"].clone(), calls[0]["ok"].clone()), (json!("act"), json!(true)), "{next}");
}

#[test]
fn an_answer_that_was_written_is_kept_for_nobody() {
    let (_scene, relay, press) = working();
    let me = Some(std::process::id());
    let mut written = Vec::new();
    deliver(&relay, &mut written, relay.answer_for(me, &press));
    let line = String::from_utf8(written).expect("an answer is text");
    assert!(line.ends_with('\n'), "{line:?}");
    let (acted, was_error) = told(&line);
    assert!(!was_error, "{acted}");
    let (next, _) = told(&relay.answer(me, LOOK));
    assert!(next["evidence"]["earlier"].is_null(), "{next}");
}

#[test]
fn a_call_that_never_reached_the_door_is_told_apart_from_one_that_was_said_and_not_answered() {
    let scratch = Scratch::for_socket_in(&std::env::temp_dir(), "att-spoke", "d.sock");
    let folder = scratch.create();
    // Nobody listens: nothing was said, and nothing was done.
    let none = speak_for(&folder.join("n.sock"), LOOK);
    assert!(matches!(none, Err(Spoke::NotSent(_))), "{none:?}");

    // A door that takes the call and hangs up: it was said, and what came of it is not known.
    let path = folder.join("d.sock");
    let listener = match UnixListener::bind(&path) {
        Ok(listener) => listener,
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            println!("SKIPPED: this place does not let a program listen on a socket ({error})");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let door = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a call comes");
        let mut line = String::new();
        io::BufReader::new(&stream).read_line(&mut line).expect("the call is said whole");
        line
    });
    let said = speak_for(&path, LOOK);
    assert!(matches!(said, Err(Spoke::Unanswered(_))), "{said:?}");
    assert!(door.join().expect("the door ran").contains("preview"), "what was said reached it");
}
