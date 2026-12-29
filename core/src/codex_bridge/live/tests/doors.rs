//! The door that ships. A request that begins or feeds a call is answered at both doors of the relay (the adapter's input and the steering socket) and goes no further, because the transport that a
//! start names when it names none is the one that signs in with an API key; everything else, a stop and the free reads included, is carried as it always was. The unit tests ask the function that
//! decides; the integrated ones run the relay that ships (`pump_with_steer`) on a pair of sockets, with a stand-in for the daemon.

use crate::codex_bridge::live::shut;
use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../../../vendors/fixtures/native_call.json");

fn requests() -> Vec<(String, bool)> {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("the fixture is JSON");
    fixture["codex"]["requests"].as_array().expect("a list").iter().map(|request| (request["method"].as_str().expect("a method").to_string(), request["spends"] == true)).collect()
}

fn request(id: Value, method: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {"threadId": "t", "outputModality": "audio"}}).to_string()
}

#[test]
fn json_escapes_do_not_change_which_requests_can_spend_voice_credits() {
    for method in ["start", "appendAudio", "appendSpeech", "appendText"] {
        let plain = request(json!(42), &format!("thread/realtime/{method}"));
        let expected = shut(&plain);
        assert!(matches!(expected, Some(Some(_))));
        for escaped in [plain.replace('/', r"\/"), plain.replace("realtime", r"real\u0074ime")] {
            assert_eq!(shut(&escaped), expected);
        }
    }
    assert_eq!(shut(r#"{"method":"thread\/realtime\/stop","id":9}"#), None);
    assert_eq!(shut(r#"{"method":"thread\/realtime\/listVoices","id":8}"#), None);
}

#[test]
fn a_request_that_spends_is_answered_with_a_refusal_that_names_its_number_and_the_others_go_through() {
    for (method, spends) in requests() {
        for id in [json!(41), json!("a-word"), json!(0)] {
            let door = shut(&request(id.clone(), &method));
            if !spends {
                assert_eq!(door, None, "{method} costs nothing and was refused");
                continue;
            }
            let answer = door.unwrap_or_else(|| panic!("{method} went through")).expect("a request with a number is answered, so that the adapter does not wait for it");
            let answer: Value = serde_json::from_str(&answer).expect("the answer is JSON");
            assert_eq!((answer["jsonrpc"].as_str(), &answer["id"]), (Some("2.0"), &id), "{method}");
            assert_eq!(answer["error"]["code"], -32601, "{method}");
            assert!(answer["error"]["message"].as_str().is_some_and(|words| words.contains("voice call")), "{method}: {answer}");
            assert!(answer.get("result").is_none(), "{method}");
        }
    }
}

#[test]
fn a_notification_that_spends_is_dropped_with_no_answer_to_a_line_that_expects_none() {
    for (method, spends) in requests().into_iter().filter(|(_, spends)| *spends) {
        let line = json!({"method": method, "params": {"threadId": "t"}}).to_string();
        assert_eq!(shut(&line), Some(None), "{method} (spends: {spends})");
    }
}

#[test]
fn what_only_mentions_a_call_is_not_one() {
    let mentions = [
        // Words of a person, in a message that is for the task.
        json!({"jsonrpc": "2.0", "id": 5, "method": "turn/start", "params": {"input": [{"type": "text", "text": "what does thread/realtime/start do?"}]}}).to_string(),
        // An answer, and a notification of the server, that name the family.
        json!({"id": 5, "result": {"note": "thread/realtime/start"}}).to_string(),
        json!({"method": "thread/realtime/started", "params": {"threadId": "t"}}).to_string(),
        // Not a message at all, and one whose method is not a word.
        "thread/realtime/start".to_string(),
        "{\"method\": \"thread/realtime/start\"".to_string(),
        json!({"id": 5, "method": 7, "params": "thread/realtime/start"}).to_string(),
        json!({"id": 5, "params": {"method": "thread/realtime/start"}}).to_string(),
    ];
    for line in mentions {
        assert_eq!(shut(&line), None, "{line}");
    }
}

#[test]
fn the_lines_of_everything_else_are_carried_as_they_were() {
    for method in ["turn/start", "turn/steer", "thread/resume", "thread/start", "account/read", "initialize", "item/commandExecution/requestApproval"] {
        assert_eq!(shut(&request(json!(1), method)), None, "{method}");
    }
}

#[cfg(unix)]
mod relay {
    use super::*;
    use crate::codex_bridge::{pump_with_steer, Framing, Link, Proxy};
    use crate::testkit::scratch::Scratch;
    use std::io::{self, BufRead, Write};
    use std::os::unix::fs::MetadataExt as _;
    use std::os::unix::net::UnixStream;
    use std::path::Path;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// What one end of the relay was told, read as it is written.
    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Sink {
        fn text(&self) -> String {
            String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
        }

        /// Waits for `what` to be written, as long as a loaded machine needs and not longer.
        fn hears(&self, what: &str) -> bool {
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
            while Instant::now() < until {
                if self.text().contains(what) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            self.text().contains(what)
        }
    }

    /// The relay that ships, between an adapter that is there until the session is dropped and a daemon that says nothing and keeps what it is told.
    struct Session {
        daemon_told: Sink,
        adapter_told: Sink,
        adapter: Option<UnixStream>,
        _daemon: UnixStream,
        done: Option<std::thread::JoinHandle<i32>>,
    }

    impl Session {
        fn start(steer: Option<&Path>) -> Session {
            let daemon_told = Sink::default();
            let (daemon, from_daemon) = UnixStream::pair().unwrap();
            let link = Link::connect_within(from_daemon, daemon_told.clone(), Framing::Lines, Proxy(None), Duration::ZERO).unwrap();
            let (adapter, adapter_input) = UnixStream::pair().unwrap();
            let adapter_told = Sink::default();
            let (output, place) = (adapter_told.clone(), steer.map(Path::to_path_buf));
            let done = std::thread::spawn(move || pump_with_steer(io::BufReader::new(adapter_input), output, link, place.as_deref()));
            Session { daemon_told, adapter_told, adapter: Some(adapter), _daemon: daemon, done: Some(done) }
        }

        /// The relay with its steering socket, once the socket is there and shut to the others; none where the place does not let a program listen on a socket (said as `SKIPPED`, as the other
        /// tests of sockets say it).
        fn start_on_socket(sock: &Path) -> Option<Session> {
            let session = Session::start(Some(sock));
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
            while !sock.exists() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            let closed_to_others = |sock: &Path| std::fs::symlink_metadata(sock).is_ok_and(|meta| meta.mode() & 0o777 == 0o600);
            while sock.exists() && !closed_to_others(sock) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            if sock.exists() {
                return Some(session);
            }
            match crate::os_socket::Listener::bind(&sock.with_extension("probe")) {
                Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                    println!("SKIPPED: this place does not let a program listen on a socket ({error})");
                    None
                }
                _ => panic!("the relay made no socket at {}", sock.display()),
            }
        }

        fn adapter_says(&mut self, line: &str) {
            let adapter = self.adapter.as_mut().expect("the adapter is there");
            adapter.write_all(line.as_bytes()).and_then(|()| adapter.write_all(b"\n")).unwrap();
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            drop(self.adapter.take());
            if let Some(done) = self.done.take() {
                let _ = done.join();
            }
        }
    }

    #[test]
    fn the_relay_that_ships_answers_a_request_for_a_call_and_carries_everything_else_on() {
        let mut session = Session::start(None);
        session.adapter_says(&request(json!(41), "thread/realtime/start"));
        session.adapter_says(&request(json!(42), "thread/realtime/stop"));
        session.adapter_says(&request(json!(43), "thread/realtime/listVoices"));
        // The lines that went through are read in the order that they were sent, and the third is the last: by then the first has been decided.
        assert!(session.daemon_told.hears("thread/realtime/listVoices"), "the free reads did not get to the daemon");
        assert!(session.adapter_told.hears("-32601"), "the adapter was not answered, and would wait for ever");
        let told = session.daemon_told.text();
        assert!(!told.contains("thread/realtime/start"), "the daemon was asked to begin a call: {told}");
        assert!(told.contains("thread/realtime/stop") && told.contains("\"id\":42"), "a stop did not get through: {told}");
        let answer: Value = serde_json::from_str(session.adapter_told.text().lines().next().expect("an answer")).expect("the answer is JSON");
        assert_eq!(answer["id"], 41, "{answer}");
    }

    fn steer_line(id: u64) -> String {
        json!({"jsonrpc": "2.0", "id": id, "method": "turn/steer", "params": {"input": [{"type": "text", "text": "also read Cargo.toml"}]}}).to_string()
    }

    #[test]
    fn a_request_for_a_call_through_the_steering_socket_is_answered_there_and_goes_no_further() {
        let scratch = Scratch::new("live-door");
        let sock = scratch.create().join("s.sock");
        let Some(session) = Session::start_on_socket(&sock) else { return };
        let mut client = UnixStream::connect(&sock).unwrap();
        client.set_read_timeout(Some(crate::testkit::slack_for(Duration::from_secs(10)))).unwrap();
        writeln!(client, "{}", request(json!(7), "thread/realtime/start")).unwrap();
        let mut reply = String::new();
        io::BufReader::new(&client).read_line(&mut reply).expect("the door answers on the socket it was asked on");
        let answer: Value = serde_json::from_str(reply.trim()).expect("the answer is JSON");
        assert_eq!((&answer["id"], &answer["error"]["code"]), (&json!(7), &json!(-32601)), "{answer}");
        // The next client is taken as ever, and a steer is carried; the daemon was told nothing of the call.
        let mut second = UnixStream::connect(&sock).unwrap();
        writeln!(second, "{}", steer_line(8)).unwrap();
        assert!(session.daemon_told.hears("turn/steer"), "a steer did not get through the door");
        assert!(!session.daemon_told.text().contains("thread/realtime"), "the daemon was told of a call: {}", session.daemon_told.text());
    }
}
