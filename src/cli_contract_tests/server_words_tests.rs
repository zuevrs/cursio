//! No server, a server that is of another build, a server that does not answer (check 5 of the audit). What a person is told when the
//! session server cannot be reached is `control::server_words`, the same words for `ps`, `read`, `--list`, `--kill-server`, `status` and
//! `report`. Before the mend `--list` and `--kill-server` said `no session server is running (No such file or directory (os error 2))`,
//! took a server that refused them for no server at all (`Broken pipe (os error 32)`), and waited for ever on one that was silent.

use crate::control::server_words;
#[cfg(unix)]
use crate::server::ask_at;
#[cfg(unix)]
use crate::wire::{Reply, Request};
use std::io::Error;
#[cfg(unix)]
use std::io::{ErrorKind, Write as _};
#[cfg(unix)]
use crate::testkit::os_socket::Listener as UnixListener;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
const NO_SERVER: &str = "no session server is running (open Cursio, or start a pane with `cursio spawn`)";

#[cfg(unix)]
#[test]
fn where_nothing_answers_the_words_say_what_to_do() {
    assert_eq!(server_words(&Error::from_raw_os_error(libc::ENOENT)), NO_SERVER);
    assert_eq!(server_words(&Error::from_raw_os_error(libc::ECONNREFUSED)), NO_SERVER);
    assert_eq!(server_words(&Error::from(ErrorKind::NotFound)), NO_SERVER);
}

#[test]
fn no_word_about_the_server_carries_the_number_of_the_system() {
    for code in 1..=106 {
        let said = server_words(&Error::from_raw_os_error(code));
        assert!(!said.contains("os error"), "errno {code}: {said}");
        assert!(said.starts_with("no session server is running") || said.starts_with("the session server: "), "errno {code}: {said}");
    }
}

/// A server that closes the connection before it has said all that it was to say (it is ending, or it has no room for one more connection to wait: `os_socket::MOST_WAITING`)
/// leaves `read_exact` to word it, and its words are the library's: `the session server: failed to fill whole buffer`, or `unexpected end of file`, which say nothing of a server.
#[test]
fn a_server_that_hung_up_before_it_answered_is_told_so_and_not_in_the_words_of_the_library() {
    let nothing = crate::wire::read_raw(&mut std::io::empty()).err().expect("a line with nothing on it has no frame");
    let cut = crate::wire::read_raw(&mut &[0_u8, 9, 0, 0, 0, b'{'][..]).err().expect("a frame that is cut short is no frame");
    assert_eq!(nothing.kind(), std::io::ErrorKind::UnexpectedEof, "{nothing:?}");
    assert_eq!(cut.kind(), std::io::ErrorKind::UnexpectedEof, "{cut:?}");
    for error in [nothing, cut] {
        assert_eq!(server_words(&error), "the session server hung up before it answered", "{error:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_server_that_took_too_long_is_told_so_and_a_refusal_is_not_given_the_name_of_the_server_twice() {
    // What a socket says when its read had a time to take and did not take it.
    assert_eq!(server_words(&Error::from_raw_os_error(libc::EAGAIN)), "the session server: it took too long");
    assert_eq!(server_words(&Error::from(ErrorKind::TimedOut)), "the session server: it took too long");
    let refusal = "the session server speaks version 1, this window 2; run `cursio --kill-server` and start again";
    assert_eq!(server_words(&Error::other(refusal)), refusal);
    // A refusal that does not name the server is given its name.
    assert_eq!(server_words(&Error::other("version 1 is too old")), "the session server: version 1 is too old");
}

/// A folder of its own for one fake server, short (a unix socket's address holds about a hundred bytes).
#[cfg(unix)]
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(format!("/tmp/cursio-words-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A server that reads the greeting and does as `then` says; `None` where the sandbox refuses a socket (the fence of a sandboxed run does).
#[cfg(unix)]
fn fake_server(
    dir: &std::path::Path,
    then: impl FnOnce(std::os::unix::net::UnixStream) + Send + 'static,
) -> Option<(PathBuf, std::thread::JoinHandle<()>)> {
    let path = dir.join("s.sock");
    let listener = match UnixListener::bind(&path) {
        Ok(listener) => listener,
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            println!("SKIPPED: the sandbox refuses a unix socket bind ({error})");
            return None;
        }
        Err(error) => panic!("bind: {error}"),
    };
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = crate::wire::read_raw(&mut stream);
            then(stream);
        }
    });
    Some((path, handle))
}

#[cfg(unix)]
#[test]
fn a_server_of_another_build_that_refuses_the_greeting_is_told_and_not_taken_for_no_server() {
    let dir = folder("refuse");
    let refusal = "the session server speaks version 1, this window 2; run `cursio --kill-server` and start again";
    let Some((path, handle)) = fake_server(&dir, move |mut stream| {
        let _ = stream.write_all(&crate::wire::control(&Reply::Error { pane: None, message: refusal.to_string() }));
    }) else {
        return;
    };
    let said = ask_at(&path, Request::List, Duration::from_secs(5)).unwrap_err();
    handle.join().unwrap();
    assert_eq!(server_words(&said), refusal, "{said:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_server_that_never_answers_is_given_up_on_and_told_so() {
    let dir = folder("silent");
    let (release, held) = std::sync::mpsc::channel::<()>();
    let Some((path, handle)) = fake_server(&dir, move |stream| {
        // Holds the connection open and says nothing until the test lets go.
        let _ = held.recv_timeout(Duration::from_secs(20));
        drop(stream);
    }) else {
        return;
    };
    let started = Instant::now();
    let said = ask_at(&path, Request::List, Duration::from_millis(300)).unwrap_err();
    let waited = started.elapsed();
    let _ = release.send(());
    handle.join().unwrap();
    assert!(waited < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(20)), "waited {waited:?} for a server that says nothing");
    assert_eq!(server_words(&said), "the session server: it took too long", "{said:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
