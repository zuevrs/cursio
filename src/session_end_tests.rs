//! The end of the standalone server, as a window waits for it (`Session::shutdown_and_wait`). The server takes its key file away as the last thing it does before it exits, so
//! that is what the window waits for: a pause of a fixed time let the update start the new build while a server with much to save was still there, and the new build joined it.
//! The servers here are threads of this process that take a file of the test's own away when they are told to end, as the real one takes `config::socket_path()` away.

use super::*;
use std::path::PathBuf;

/// A server that greets, and when it is told to end takes the file at `key` away after `late`: slow to let go when `late` is long, and never when it is none.
fn ends_after(key: PathBuf, late: Option<Duration>) -> UnixStream {
    let (window, server) = UnixStream::pair().expect("a socket pair");
    std::thread::Builder::new()
        .name("a server that ends".into())
        .spawn(move || {
            let mut write = server.try_clone().expect("the server's end of the pair twice");
            let mut read = BufReader::new(server);
            if wire::read_raw(&mut read).is_err() {
                return;
            }
            let welcome = Reply::Welcome {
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
            };
            let _ = write.write_all(&wire::control(&welcome));
            while let Ok(raw) = wire::read_raw(&mut read) {
                if let (Ok(wire::Incoming::Request(Request::Shutdown)), Some(late)) = (raw.into_incoming(), late) {
                    std::thread::sleep(late);
                    let _ = std::fs::remove_file(&key);
                }
            }
        })
        .expect("a thread");
    window
}

/// A key file that is there, in a folder of the test's own, and the session of a server that takes it away `late` after it is told to end.
fn standing(name: &str, late: Option<Duration>, persistent: bool) -> (PathBuf, Session) {
    let key = crate::testkit::scratch::fresh(name).join("cursio.sock");
    std::fs::write(&key, b"").expect("a key file");
    let session = Session::over(ends_after(key.clone(), late), persistent, None).expect("a session");
    (key, session)
}

#[test]
fn a_server_that_is_slow_to_let_go_of_its_key_file_is_waited_for_until_it_has() {
    // It lets go 700 ms after it is told: the 350 ms that the window paused before are over long before.
    let (key, session) = standing("end-slow", Some(Duration::from_millis(700)), true);
    session.shutdown_and_wait(&key, crate::testkit::slack_for(Duration::from_secs(10))).expect("a server that ends is waited for");
    assert!(!key.exists(), "the wait was over while the server's key file was still there");
    session.close();
}

#[test]
fn a_server_that_does_not_let_go_is_given_up_on_in_words_and_its_key_file_stays() {
    let (key, session) = standing("end-stays", None, true);
    let words = session.shutdown_and_wait(&key, crate::testkit::slack_for(Duration::from_millis(400))).expect_err("a server that stays is not waited for for ever");
    assert_eq!(words, "the server that holds your panes did not end in time");
    assert!(key.exists(), "the window took away a file that is the server's");
    session.close();
}

#[test]
fn a_computer_and_the_windows_own_server_are_not_waited_for_by_a_file_of_this_mac() {
    for (name, persistent, computer) in [("end-far", true, Some("far")), ("end-inside", false, None)] {
        // The file of this Mac is there for good: a wait that looked at it would end with the words of giving up.
        let (key, session) = standing(name, None, persistent);
        if let Some(computer) = computer {
            session.set_machine_for_test(computer);
        }
        session.shutdown_and_wait(&key, crate::testkit::slack_for(Duration::from_secs(1))).unwrap_or_else(|words| panic!("{name}: {words}"));
        assert!(key.exists(), "{name}: the file of this Mac is not theirs to take away");
        session.close();
    }
}
