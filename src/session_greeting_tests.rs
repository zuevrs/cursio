//! How long a session waits for the greeting of its server, on each road (`greeting_wait`). A standalone server is another process, and a
//! computer across the network is another computer: a greeting that does not come is one that may be stuck. The server of the window's own
//! process (`Session::connect(false)`) is a thread of it, so a greeting that is late there means that the process was not run (a loaded
//! machine, a stopped one), and the 3 s that suit a process of its own gave a false "not available" and a second server for it.

use super::*;

/// A server of this process that hears the hello, says nothing for `late` and then says welcome, as a server thread that the machine did
/// not run in time does. It stays until the window hangs up, as a server does.
fn greets_after(late: Duration) -> UnixStream {
    let (window, server) = UnixStream::pair().expect("a socket pair");
    std::thread::Builder::new()
        .name("a late server".into())
        .spawn(move || {
            let mut write = server.try_clone().expect("the server's end of the pair twice");
            let mut read = BufReader::new(server);
            if wire::read_raw(&mut read).is_err() {
                return;
            }
            std::thread::sleep(late);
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
            while wire::read_raw(&mut read).is_ok() {}
        })
        .expect("a thread");
    window
}

#[test]
fn each_road_waits_for_its_greeting_as_long_as_it_did_and_the_windows_own_server_longer_than_a_standalone_one() {
    // By value, so that a change of one of them is seen here and nowhere else: the standalone and the remote roads keep what they had.
    assert_eq!(GREETING, Duration::from_secs(3), "a standalone server on this Mac");
    assert_eq!(GREETING_REMOTE, Duration::from_secs(20), "a computer across the network");
    assert_eq!(GREETING_INSIDE, Duration::from_secs(20), "the server that is a thread of the window's own process");
    assert!(GREETING_INSIDE > GREETING, "a late greeting inside the process is a process that was not run, not a server that is stuck");
    // A stream with no `Reach` is the window's own server; one with a `Reach` waits as long as that says (`connect(true)` and `remote` give theirs).
    assert_eq!(greeting_wait(None), GREETING_INSIDE);
    let reach = |greeting| Reach {
        existing: Arc::new(|| Err(std::io::ErrorKind::ConnectionRefused.into())),
        start: Arc::new(|| Err(std::io::ErrorKind::ConnectionRefused.into())),
        give_up: GIVE_UP,
        greeting,
        pace: Pace::Near,
        host: String::new(),
    };
    assert_eq!(greeting_wait(Some(&reach(GREETING))), GREETING);
    assert_eq!(greeting_wait(Some(&reach(GREETING_REMOTE))), GREETING_REMOTE);
}

#[test]
fn a_server_of_the_windows_own_that_greets_after_the_wait_of_a_standalone_one_is_still_waited_for() {
    // Later than the 3 s that a standalone server has (`GREETING`), and well within what a window's own is given.
    let late = GREETING + Duration::from_secs(1);
    let began = Instant::now();
    let outcome = Session::over(greets_after(late), false, None);
    let waited = began.elapsed();
    let session = outcome.unwrap_or_else(|error| panic!("a greeting due after {late:?} was given up on after {waited:?}: {error}"));
    assert!(waited >= late, "the welcome was heard after {waited:?}, before the server said it at {late:?}");
    session.close();
}
