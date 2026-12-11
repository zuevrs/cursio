//! The press of `End all panes and restart server` on a server that does not end when it is asked (`session_end_server`): the window asks, and a few seconds later the system's own signals end it, with a real program that
//! hears nothing and ignores the first signal. The server is THIS test program started again (`CURSIO_END_TEST_SERVER`): the program that listens at the socket must be one of Cursio's own, and it is found by the
//! system saying who listens there. It makes no pane and starts no agent.

use super::hostile_kit::{Closing, scripted};
use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
use std::os::fd::IntoRawFd as _;
use std::os::unix::net::UnixListener;
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicI32;

/// Set in the child that is to be the stand-in for the server that does not end; its value is the file where it writes a letter for each end signal that it was sent.
const CHILD: &str = "CURSIO_END_TEST_SERVER";
const CHILD_TEST: &str = "session::end_server_tests::a_child_is_the_stand_in_server_when_the_test_that_started_it_asks";

/// The descriptor of the file that the signal handler writes to.
static SAID: AtomicI32 = AtomicI32::new(-1);

extern "C" fn on_terminate(_signal: libc::c_int) {
    let fd = SAID.load(Ordering::Relaxed);
    // SAFETY: `write` may be called from a signal handler; the descriptor is a file that this process opened for the purpose and one byte is written from a static.
    unsafe {
        libc::write(fd, b"T".as_ptr().cast(), 1);
    }
}

/// What a child that is this test program does when `CURSIO_END_TEST_SERVER` is set: listens at the socket that it is told (`CURSIO_END_TEST_SOCKET`), takes every connection and reads nothing, notes in a file that it was sent
/// the signal to end, and goes on. It does nothing in a plain run of the tests.
#[test]
fn a_child_is_the_stand_in_server_when_the_test_that_started_it_asks() {
    let Some(said) = std::env::var_os(CHILD) else {
        return;
    };
    let socket = std::env::var_os("CURSIO_END_TEST_SOCKET").expect("the socket to listen at");
    let file = std::fs::OpenOptions::new().create(true).append(true).open(said).expect("the file for what is said");
    SAID.store(file.into_raw_fd(), Ordering::Relaxed);
    // SAFETY: the handler only writes one byte to a descriptor; it replaces the default, which ends the program.
    unsafe {
        libc::signal(libc::SIGTERM, on_terminate as *const () as libc::sighandler_t);
    }
    let listener = UnixListener::bind(socket).expect("the socket of the stand-in");
    let mut held = Vec::new();
    for stream in listener.incoming().flatten() {
        held.push(stream);
    }
}

#[test]
fn a_server_that_does_not_end_when_asked_is_told_by_a_signal_then_killed_and_its_socket_is_taken_away() {
    let dir = Scratch::for_socket_in(&std::env::temp_dir(), "end-server", "cursio.sock");
    dir.create();
    let key_file = dir.path().join("cursio.sock");
    let said = dir.path().join("said");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", CHILD_TEST, "--nocapture", "--test-threads=1"])
        .env(CHILD, &said)
        .env("CURSIO_END_TEST_SOCKET", &key_file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("this test program starts again as the stand-in");
    let pid = child.id();
    let until = Instant::now() + slack_for(Duration::from_secs(20));
    while !key_file.exists() {
        assert!(Instant::now() < until, "the stand-in never listened");
        std::thread::sleep(Duration::from_millis(20));
    }
    // The window that presses the button has a server of the persistent kind; what it says to its own server is not the stand-in's concern.
    let far_end = scripted(move |_, mut write, mut read| {
        let _ = write.write_all(&wire::control(&Reply::Welcome {
            version: wire::VERSION,
            server_id: 1,
            pid: 1,
            panes: Vec::new(),
            chat_tokens: true,
            parent_panes: Vec::new(),
            plugins: false,
            manager: true,
            wake: None,
            park: true,
            reads: Vec::new(),
            build: None,
        }));
        while wire::read_raw(&mut read).is_ok() {}
    });
    let reach = Reach {
        existing: far_end.connect.clone(),
        start: far_end.connect.clone(),
        give_up: slack_for(Duration::from_secs(10)),
        greeting: slack_for(Duration::from_secs(10)),
        pace: Pace::Near,
        host: String::new(),
    };
    let session = Closing(Session::over((far_end.connect)().unwrap(), true, Some(reach)).unwrap());

    let began = Instant::now();
    let ended = session.shutdown_and_wait(&key_file, Duration::from_secs(30));
    let took = began.elapsed();
    assert_eq!(ended, Ok(()), "the press ends the server for sure");
    assert!(took >= end_server::TERMINATE_AFTER, "it is told to end by a signal only after the asks had their time: {took:?}");
    assert!(took < slack_for(Duration::from_secs(25)), "and it does not wait for ever: {took:?}");
    assert!(!key_file.exists(), "the socket of a program that was killed is taken away, for it could not");
    // SAFETY: signal 0 only asks whether the process is there.
    assert!(unsafe { libc::kill(pid as libc::pid_t, 0) } != 0, "the server is gone");
    assert_eq!(std::fs::read(&said).unwrap_or_default(), b"T", "it was sent the signal to end once, and went on until it was killed");
    // The window's own end of the story: a second press, with nothing there, is no work.
    let again = Instant::now();
    assert_eq!(session.shutdown_and_wait(&key_file, Duration::from_secs(5)), Ok(()));
    assert!(again.elapsed() < slack_for(Duration::from_secs(2)));
    let _ = child.wait();
}
