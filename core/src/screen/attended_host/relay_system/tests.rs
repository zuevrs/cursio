//! The relay's door over a real socket and the system's own word of who connected: the sender of a call is the program that the system names on its connection, and nothing the line says.

use super::*;
use crate::screen::attended_host::relay::Seats;
use crate::screen::attended_host::station::tests::{scene, window};
use crate::screen::attended_host::tests::{THREAD, said};
use crate::screen::attended_ui as ui;
use crate::screen::attended_ui::Controller as _;
use crate::testkit::scratch::Scratch;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::path::Path;
use std::process::{Command, Stdio};

/// The program of the pane of the Thread under test, as the window would know it.
struct Pane(u32);

impl Seats for Pane {
    fn thread_at(&self, pid: u32) -> Option<String> {
        (pid == self.0).then(|| THREAD.to_string())
    }
}

/// The relay at `path`, over the station of the scene and a pane whose program is `pane`. None where the place does not let a program listen on a socket (said as `SKIPPED`).
fn listening(scene: &crate::screen::attended_host::station::tests::Scene, pane: u32, path: &Path) -> Option<()> {
    let relay = Relay::new(scene.station.clone(), Arc::new(System), Arc::new(Pane(pane)));
    match start(relay, path) {
        Ok(()) => Some(()),
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            println!("SKIPPED: this place does not let a program listen on a socket ({error})");
            None
        }
        Err(error) => panic!("{error}"),
    }
}

/// What this program says on a connection, and what comes back until the other end is done.
fn ask(path: &Path, line: &[u8]) -> String {
    let mut stream = UnixStream::connect(path).expect("the relay is listening");
    stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    // A line that is too long is hung up on before it is all written: what the other end says of that is the answer, and a refusal to take it all is no failure here.
    let _ = stream.write_all(line);
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer
}

fn told(answer: &str) -> (Value, bool) {
    said(&serde_json::from_str(answer.trim()).unwrap_or_else(|error| panic!("{error}: {answer:?}")))
}

/// A scene in which the person has said Go for the Thread and the right to work the window.
fn opened() -> crate::screen::attended_host::station::tests::Scene {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    scene
}

#[test]
fn the_system_says_which_program_started_a_program() {
    assert_eq!(System.parent(std::process::id()), Some(std::os::unix::process::parent_id()));
    assert_eq!(System.parent(u32::MAX), None);
}

#[test]
fn a_call_on_the_socket_is_answered_for_the_program_of_the_pane_and_for_no_other_program() {
    let scene = opened();
    let scratch = Scratch::new("attended-relay");
    let folder = scratch.create();
    let (own, other) = (folder.join("a.sock"), folder.join("b.sock"));
    let Some(()) = listening(&scene, std::process::id(), &own) else { return };
    listening(&scene, u32::MAX, &other).expect("a second door listens where the first did");
    // A second program does not take over the name that the first answers at.
    let taken = start(Relay::new(scene.station.clone(), Arc::new(System), Arc::new(Pane(u32::MAX))), &own);
    assert_eq!(taken.expect_err("the name is answered at").kind(), io::ErrorKind::AddrInUse);

    // The program that connects is this one, and it is the program of the pane: its call is the Thread's, from the Go to the step.
    let (looked, was_error) = told(&ask(&own, b"{\"op\":\"preview\"}\n"));
    assert!(!was_error, "{looked}");
    let frame = looked["tree"]["frame"].clone();
    let save = looked["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("Save").clone();
    let press = json!({ "op": "act", "frame": frame, "selector": { "id": save["id"] }, "action": { "kind": "press" } });
    let (acted, was_error) = told(&ask(&own, format!("{press}\n").as_bytes()));
    assert!(!was_error, "{acted}");
    assert!(scene.machine.asked.locked().iter().any(|request| request["op"] == "act"));

    // The same words from a program that no pane of a Thread started are no Thread's, whatever they say of who sends them.
    let asked = scene.machine.asked.locked().len();
    for line in [json!({ "op": "preview" }), json!({ "op": "preview", "thread": THREAD }), json!({ "op": "preview", "sender": THREAD, "pane": 11 })] {
        let (refused, was_error) = told(&ask(&other, format!("{line}\n").as_bytes()));
        assert!(was_error && refused["evidence"]["code"] == "not_connected", "{line}: {refused}");
    }
    assert_eq!(scene.machine.asked.locked().len(), asked, "nothing of it reached the window");

    // The person's Stop ends it for the pane's own program too.
    scene.press(ui::Intent::Stop);
    let (after, was_error) = told(&ask(&own, format!("{press}\n").as_bytes()));
    assert!(was_error && after["evidence"]["code"] == "not_connected", "{after}");
}

#[test]
fn a_program_that_the_pane_started_is_the_pane_and_the_same_program_without_it_is_not() {
    let probe = Command::new("sh").args(["-c", "command -v nc"]).stdout(Stdio::null()).status();
    if !probe.is_ok_and(|status| status.success()) {
        println!("SKIPPED: this place has no `nc` to speak to a socket with");
        return;
    }
    let scene = opened();
    let scratch = Scratch::new("attended-relay-kin");
    let folder = scratch.create();
    let (pane, stray) = (folder.join("p.sock"), folder.join("s.sock"));
    let Some(()) = listening(&scene, std::process::id(), &pane) else { return };
    listening(&scene, u32::MAX, &stray).expect("a second door listens where the first did");
    let speak = |path: &Path| {
        let output = Command::new("sh")
            .args(["-c", "printf '%s\\n' '{\"op\":\"preview\"}' | nc -U \"$SOCK\""])
            .env("SOCK", path)
            .stderr(Stdio::null())
            .output()
            .expect("sh runs");
        String::from_utf8_lossy(&output.stdout).to_string()
    };
    // `nc` is a program of `sh`, which is a program of this one: the pane's. The system says so on the connection, and that is all the relay is told.
    let (looked, was_error) = told(&speak(&pane));
    assert!(!was_error, "{looked}");
    let (refused, was_error) = told(&speak(&stray));
    assert!(was_error && refused["evidence"]["code"] == "not_connected", "{refused}");
}

#[test]
fn a_line_that_does_not_end_or_runs_too_long_is_no_call_and_gets_no_answer() {
    let scene = opened();
    let scratch = Scratch::new("attended-relay-framing");
    let path = scratch.create().join("f.sock");
    let Some(()) = listening(&scene, std::process::id(), &path) else { return };
    let asked = scene.machine.asked.locked().len();
    assert_eq!(ask(&path, b"{\"op\":\"preview\"}"), "", "a line that was not ended");
    let long = vec![b'a'; (MOST_CALL as usize) + 10];
    assert_eq!(ask(&path, &long), "", "a line longer than a call can be");
    assert_eq!(scene.machine.asked.locked().len(), asked, "nothing of it reached the window");
    // The door still answers the next call.
    let (looked, was_error) = told(&ask(&path, b"{\"op\":\"preview\"}\n"));
    assert!(!was_error, "{looked}");
}

#[test]
fn a_program_that_speaks_gets_one_line_back_and_a_door_that_is_not_there_is_an_error() {
    let scene = opened();
    let scratch = Scratch::new("attended-relay-speak");
    let path = scratch.create().join("s.sock");
    assert!(speak(&path, "{\"op\":\"preview\"}").is_err(), "nothing listens yet");
    let Some(()) = listening(&scene, std::process::id(), &path) else { return };
    let answer = speak(&path, "  {\"op\":\"preview\"}\n\n").expect("the door answers");
    let (looked, was_error) = told(&answer);
    assert!(!was_error && !answer.contains('\n'), "{answer}");
    assert!(looked["tree"].is_object(), "{looked}");
    // After the person's Stop the door still answers, and says that nothing is open.
    scene.press(ui::Intent::Stop);
    let (after, was_error) = told(&speak(&path, "{\"op\":\"preview\"}").expect("the door answers"));
    assert!(was_error && after["evidence"]["code"] == "not_connected", "{after}");
}
