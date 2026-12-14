//! The press of `End all panes and restart server` on a server that does not end when it is asked, on Windows (`session_end_server`; `session_end_server_tests.rs` is the same for a Unix). The window asks, and a few seconds
//! later the program that the key file names is ended by the system's own call, if it is still the server that wrote the file. The server is THIS test program started again (`CURSIO_END_TEST_SERVER`): it listens where
//! it is told, which writes the key file with its own number, takes every connection and reads nothing, so it never ends when it is asked. It makes no pane and starts no agent. What is driven is the end itself
//! (`Ending::step`) with the times that the press would have waited, so that no test waits for them.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Instant, SystemTime};

/// Set in the child that is to be the stand-in for the server that does not end.
const CHILD: &str = "CURSIO_END_TEST_SERVER";
/// Where the stand-in writes the key file, which is the name that a server is found by.
const SOCKET: &str = "CURSIO_END_TEST_SOCKET";
const CHILD_TEST: &str = "session::end_server::windows_tests::a_child_is_the_stand_in_server_when_the_test_that_started_it_asks";

/// What a child that is this test program does when `CURSIO_END_TEST_SERVER` is set: listens where it is told, takes every connection and reads nothing, and goes on until it is ended. It does nothing in a plain run
/// of the tests.
#[test]
fn a_child_is_the_stand_in_server_when_the_test_that_started_it_asks() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let socket = std::env::var_os(SOCKET).expect("the key file to write");
    let listener = crate::testkit::os_socket::Listener::bind(socket).expect("the stand-in listens");
    let mut held = Vec::new();
    for stream in listener.incoming().flatten() {
        held.push(stream);
    }
}

/// A program that a test started, taken away at the end of the test whatever it came to.
struct Ends(Child);

impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// This test program started again as the stand-in server, waited for until its key file is there.
fn stand_in(dir: &Path) -> (Ends, PathBuf) {
    let key_file = dir.join("server.json");
    let child = Command::new(std::env::current_exe().expect("the test program"))
        .args(["--exact", CHILD_TEST, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .env(SOCKET, &key_file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("this test program starts again as the stand-in");
    let child = Ends(child);
    let until = Instant::now() + slack_for(Duration::from_secs(30));
    while !key_file.exists() {
        assert!(Instant::now() < until, "the stand-in never listened");
        std::thread::sleep(Duration::from_millis(20));
    }
    (child, key_file)
}

/// Whether `child` has ended within `wait`, looking every 10 ms.
fn ends_within(child: &mut Ends, wait: Duration) -> bool {
    let until = Instant::now() + slack_for(wait);
    loop {
        if child.0.try_wait().expect("the program can be asked").is_some() {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Puts the time that the key file was last written at `when`: what a server that began long ago has, and one that began after has not.
fn written_at(key_file: &Path, when: SystemTime) {
    std::fs::OpenOptions::new().write(true).open(key_file).expect("the key file is opened").set_modified(when).expect("its time is set");
}

#[test]
fn a_server_that_does_not_end_when_asked_is_ended_after_its_grace_and_its_key_file_is_taken_away() {
    let dir = Scratch::new("end-server-win");
    dir.create();
    let (mut child, key_file) = stand_in(dir.path());
    let mut ending = Ending::default();
    ending.step(&key_file, Duration::ZERO);
    ending.step(&key_file, KILL_AFTER / 2);
    std::thread::sleep(Duration::from_millis(300));
    assert!(child.0.try_wait().expect("the program can be asked").is_none(), "it is given the time that the asks have before anything is done to it");
    ending.step(&key_file, KILL_AFTER);
    assert!(ends_within(&mut child, Duration::from_secs(10)), "the server that did not end when it was asked is ended by the press");
    // A program that was ended cannot take its key file away: the press does, once the program is gone.
    ending.step(&key_file, KILL_AFTER + Duration::from_millis(10));
    assert!(!key_file.exists(), "the key file of a program that was ended is taken away, for it could not");
}

#[test]
fn a_program_that_began_after_the_key_file_was_written_is_not_the_server_and_is_not_ended() {
    let dir = Scratch::new("end-server-win-later");
    dir.create();
    let (mut child, key_file) = stand_in(dir.path());
    // The file says that its server wrote it an hour ago, so a program that began a moment ago with the same number is another one that was given it.
    written_at(&key_file, SystemTime::now() - Duration::from_secs(3600));
    let mut ending = Ending::default();
    ending.step(&key_file, KILL_AFTER);
    ending.step(&key_file, KILL_AFTER * 2);
    assert!(!ends_within(&mut child, Duration::from_millis(500)), "a program that began after the key file was written is not the server that wrote it");
    assert!(key_file.exists(), "and the key file of a server that is still there is not taken away");
}

#[test]
fn a_program_that_is_not_cursios_own_is_not_ended_whatever_the_key_file_says() {
    let dir = Scratch::new("end-server-win-other");
    dir.create();
    let other = Command::new("ping.exe").args(["-n", "60", "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("a program of the system's own");
    let mut other = Ends(other);
    let key_file = dir.path().join("server.json");
    let said = format!("{{\"layout\":1,\"port\":9,\"key\":\"{}\",\"pid\":{}}}", "0".repeat(64), other.0.id());
    std::fs::write(&key_file, said).expect("a key file that names it");
    let mut ending = Ending::default();
    ending.step(&key_file, KILL_AFTER);
    ending.step(&key_file, KILL_AFTER * 2);
    assert!(!ends_within(&mut other, Duration::from_millis(500)), "only a program of Cursio's own is ended by the press");
}
