//! The side channel that `cursio acp` steers a running Thread of Codex through (`CURSIO_CODEX_STEER_SOCK`; the read of the doors that open
//! inward, s1): a socket that the relay listens on and that hands what it reads to Codex as it is. Who can reach it, and who is told what a
//! person typed, are pinned here, each with a real socket in a folder of the test's own and a stand-in for the daemon.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(unix)]
use crate::os_socket::Listener as UnixListener;

/// What the daemon was told, as it would read it on the proxy's input.
#[derive(Clone, Default)]
#[cfg(unix)]
struct Told(Arc<Mutex<Vec<u8>>>);

#[cfg(unix)]
impl Write for Told {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(unix)]
impl Told {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }

    /// Waits for `what` to be said to the daemon, as long as a loaded machine needs and not longer.
    fn hears(&self, what: &str, within: Duration) -> bool {
        let until = Instant::now() + within;
        while Instant::now() < until {
            if self.text().contains(what) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        self.text().contains(what)
    }
}

/// A relay on a steering socket, as `cursio app-server` runs one: a daemon that says nothing and keeps what it is told, and an adapter that
/// is there until the relay is dropped.
#[cfg(unix)]
struct Relay {
    told: Told,
    adapter: Option<UnixStream>,
    _daemon: UnixStream,
    done: Option<std::thread::JoinHandle<i32>>,
}

#[cfg(unix)]
impl Relay {
    /// The relay, once its socket is there; none where the place does not let a program listen on a socket (said as `SKIPPED`, as the
    /// other tests of sockets say it). A relay that has no socket for any other reason fails the test.
    #[cfg(unix)]
    fn start(sock: &Path) -> Option<Relay> {
        let told = Told::default();
        let (daemon, from_daemon) = UnixStream::pair().unwrap();
        let link = Link::connect_within(from_daemon, told.clone(), Framing::Lines, Proxy(None), Duration::ZERO).unwrap();
        let (adapter, adapter_input) = UnixStream::pair().unwrap();
        let place = sock.to_path_buf();
        let done = std::thread::spawn(move || pump_with_steer(io::BufReader::new(adapter_input), io::sink(), link, Some(&place)));
        let relay = Relay { told, adapter: Some(adapter), _daemon: daemon, done: Some(done) };
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while !sock.exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        // The file is there from the bind, the socket listens a moment after it and the file is shut a moment after that (`peer::bind_private`): a test
        // that connects, or reads the mode, at once finds a socket that refuses or a file as the umask made it. The relay is ready when its file is shut;
        // one that never is is left to the test that pins the mode, after the deadline.
        let shut = |sock: &Path| std::fs::symlink_metadata(sock).is_ok_and(|meta| meta.mode() & 0o777 == 0o600);
        while sock.exists() && !shut(sock) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        if sock.exists() {
            return Some(relay);
        }
        let probe = sock.with_extension("probe");
        match UnixListener::bind(&probe) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                println!("SKIPPED: this place does not let a program listen on a socket ({error})");
                None
            }
            _ => panic!("the relay made no socket at {}", sock.display()),
        }
    }
}

#[cfg(unix)]
impl Drop for Relay {
    fn drop(&mut self) {
        drop(self.adapter.take());
        if let Some(done) = self.done.take() {
            let _ = done.join();
        }
    }
}

#[cfg(unix)]
fn steer_line(id: u64) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": "turn/steer", "params": {"input": [{"type": "text", "text": "also read Cargo.toml"}]}})
        .to_string()
}

#[cfg(unix)]
#[test]
fn the_steering_socket_of_a_thread_is_made_in_a_folder_of_the_users_alone() {
    let socket = steer_socket_for_child();
    let folder = socket.parent().unwrap();
    // SAFETY: geteuid cannot fail.
    let me = unsafe { libc::geteuid() };
    let meta = std::fs::symlink_metadata(folder).unwrap();
    assert!(
        meta.is_dir() && meta.uid() == me && meta.mode() & 0o077 == 0,
        "{} is not a folder of this user's alone (mode {:o}): a name in the temporary folder is one that anyone can work out and make first",
        folder.display(),
        meta.mode() & 0o7777
    );
    assert_ne!(folder, std::env::temp_dir(), "the temporary folder itself is anyone's");
    assert_ne!(socket, steer_socket_for_child(), "each relay has a name of its own");
    assert_eq!(crate::config::socket_path_problem(&socket), None, "a name that does not fit a socket would steer nothing");
}

#[cfg(unix)]
#[test]
fn the_socket_that_the_relay_listens_on_is_for_the_user_alone() {
    let scratch = Scratch::new("steer-mode");
    let sock = scratch.create().join("s.sock");
    let Some(_relay) = Relay::start(&sock) else { return };
    let mode = std::fs::symlink_metadata(&sock).unwrap().mode() & 0o777;
    assert_eq!(mode, 0o600, "mode {mode:o}: whatever the umask says, the file is shut to the others");
}

#[cfg(unix)]
#[test]
fn what_a_person_typed_is_not_sent_to_a_socket_in_a_folder_that_others_can_enter() {
    let scratch = Scratch::new("steer-open");
    let folder = scratch.create();
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o777)).unwrap();
    let sock = folder.join("s.sock");
    let listener = match UnixListener::bind(&sock) {
        Ok(listener) => listener,
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            println!("SKIPPED: this place does not let a program listen on a socket ({error})");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let met = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = met.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            counted.fetch_add(1, Ordering::SeqCst);
            drop(stream);
        }
    });
    assert_eq!(send_steer_via_socket(&sock, &steer_line(1)), None);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(met.load(Ordering::SeqCst), 0, "the line was taken to a socket that a squatter could have made there");
}

#[cfg(unix)]
#[test]
fn a_client_that_says_nothing_does_not_hold_up_the_steers_that_come_after_it() {
    let scratch = Scratch::new("steer-slow");
    let sock = scratch.create().join("s.sock");
    let Some(relay) = Relay::start(&sock) else { return };
    let silent = UnixStream::connect(&sock).unwrap();
    let mut second = UnixStream::connect(&sock).unwrap();
    writeln!(second, "{}", steer_line(7)).unwrap();
    assert!(
        relay.told.hears("turn/steer", Duration::from_secs(10)),
        "a connection that never sends a line stopped the relay from reading the next one"
    );
    drop(silent);
}

#[cfg(unix)]
#[test]
fn a_line_without_an_end_is_not_read_for_ever() {
    let scratch = Scratch::new("steer-long");
    let sock = scratch.create().join("s.sock");
    let Some(relay) = Relay::start(&sock) else { return };
    let mut long = UnixStream::connect(&sock).unwrap();
    long.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut sending = long.try_clone().unwrap();
    let writer = std::thread::spawn(move || {
        let chunk = vec![b'a'; 1 << 20];
        for _ in 0..=(MOST_IN_A_LINE >> 20) + 1 {
            if sending.write_all(&chunk).is_err() {
                return;
            }
        }
    });
    let mut byte = [0u8; 1];
    match long.read(&mut byte) {
        Ok(0) => {}
        Err(error) if !matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
        other => panic!("the relay went on reading a line that is longer than the most a line may be ({MOST_IN_A_LINE} bytes): {other:?}"),
    }
    drop(long);
    let _ = writer.join();
    assert!(!relay.told.text().contains("aaaa"), "a line that long was handed on to Codex");
}
