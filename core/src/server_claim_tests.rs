//! The claim of the socket by a session server (`server_claim.rs`, b228): two servers that come to one socket together leave ONE that owns
//! it, and the other ends without a word of error. A server is never put out by one that comes after it.
//!
//! What these use is the claim itself and real sockets in a folder of the test's own, never `run_daemon` (it installs the handlers of the
//! signals in the process, runs the loops of a server and ends the process by itself when nothing is left to keep).

use super::claim::{Claim, claim, claim_within};
use super::*;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::sync::Barrier;

/// A folder of the test's own. Short on purpose: a socket's path is cut at 104 bytes on a Mac (`server_socket_path_tests.rs` is for those that are not).
fn folder(name: &str) -> PathBuf {
    // On Windows `/tmp` is the root of the drive that the test runs on, which is nobody's folder to write in: the temporary folder is the place
    // that a run that must not touch the drive points elsewhere, and there is no path that is too long for a key file.
    #[cfg(windows)]
    let root = std::env::temp_dir();
    #[cfg(not(windows))]
    let root = PathBuf::from("/tmp");
    let dir = root.join(format!("cursio-claim-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Is the connection that was made at `path` the one that `listener` is given? A path that leads to another server's socket is not.
fn reaches(listener: &UnixListener, path: &Path) -> bool {
    let Ok(_stream) = crate::testkit::ports::through_the_pool(|| UnixStream::connect(path)) else {
        return false;
    };
    listener.set_nonblocking(true).unwrap();
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        match listener.accept() {
            Ok(_) => return true,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(1)),
            Err(_) => return false,
        }
    }
    false
}

fn mine(found: std::io::Result<Claim>) -> Option<(UnixListener, Option<std::fs::File>)> {
    match found {
        Ok(Claim::Mine { listener, _turn }) => Some((listener, _turn)),
        _ => None,
    }
}

const SERVERS: usize = 6;
const ROUNDS: usize = 400;

#[test]
fn servers_that_come_to_one_socket_together_leave_one_that_owns_it_and_the_rest_have_nothing_to_do() {
    let dir = folder("together");
    let mut faults = Vec::new();
    for round in 0..ROUNDS {
        let path = dir.join(format!("r{round}.sock"));
        let gate = Arc::new(Barrier::new(SERVERS));
        let servers: Vec<_> = (0..SERVERS)
            .map(|_| {
                let (path, gate) = (path.clone(), gate.clone());
                std::thread::spawn(move || {
                    gate.wait();
                    claim(&path)
                })
            })
            .collect();
        let found: Vec<std::io::Result<Claim>> = servers.into_iter().map(|server| server.join().unwrap()).collect();
        let errors: Vec<String> = found.iter().filter_map(|found| found.as_ref().err()).map(|error| error.to_string()).collect();
        let owners: Vec<_> = found.into_iter().filter_map(mine).collect();
        if owners.len() != 1 || !errors.is_empty() {
            faults.push(format!("round {round}: {} servers own the socket, {} ended with an error {errors:?}", owners.len(), errors.len()));
        } else if !reaches(&owners[0].0, &path) {
            faults.push(format!("round {round}: the one that owns the socket is not the one that a window reaches by its name"));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        faults.is_empty(),
        "{} of {ROUNDS} rounds had no single owner of the socket; the first: {}",
        faults.len(),
        faults.first().map(String::as_str).unwrap_or(""),
    );
}

#[cfg(unix)]
#[test]
fn a_server_that_answers_is_never_put_out_by_one_that_comes_after_it() {
    let dir = folder("answers");
    let path = dir.join("cursio.sock");
    // A server that holds no turn: one of a build from before there was one, or one that a person started by hand with another program.
    let listener = UnixListener::bind(&path).unwrap();
    let before = std::fs::metadata(&path).unwrap().ino();

    for _ in 0..3 {
        assert!(matches!(claim(&path), Ok(Claim::Theirs)), "a server answers there: this one has nothing to do");
    }
    assert_eq!(std::fs::metadata(&path).unwrap().ino(), before, "the socket of the one that answers was not taken away");
    assert!(reaches(&listener, &path), "and it is still the one that a window reaches");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_socket_that_nobody_answers_at_is_taken_over() {
    let dir = folder("stale");
    let path = dir.join("cursio.sock");
    // What a server that was killed leaves: the file of its socket, with nobody behind it.
    drop(UnixListener::bind(&path).unwrap());
    assert!(path.exists() && UnixStream::connect(&path).is_err());

    let (listener, _turn) = mine(claim(&path)).expect("nobody answers: the socket is this one's");
    assert!(reaches(&listener, &path));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_server_that_has_the_turn_is_the_server_before_its_socket_is_there_and_no_other_makes_one() {
    let dir = folder("turn");
    let path = dir.join("cursio.sock");
    let first = claim(&path).unwrap();
    assert!(matches!(first, Claim::Mine { .. }));
    // The moment between taking the turn and binding the socket, as the second sees it: the file is not there, and nobody answers.
    std::fs::remove_file(&path).unwrap();

    assert!(matches!(claim_within(&path, Duration::from_millis(50)), Ok(Claim::Theirs)), "the turn is held: the other server is this one, coming up");
    assert!(!path.exists(), "and it made no socket of its own where the first one is to make its");
    drop(first);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_server_waits_for_the_turn_of_one_that_is_on_its_way_out_and_has_the_socket_when_it_is_gone() {
    let dir = folder("leaving");
    let path = dir.join("cursio.sock");
    let first = claim(&path).unwrap();
    assert!(matches!(first, Claim::Mine { .. }));
    // What the old one has done just before it ends (`run_daemon`'s idle end): its socket is taken away, and the process is not gone yet.
    std::fs::remove_file(&path).unwrap();
    let leaving = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        drop(first);
    });

    let started = Instant::now();
    let found = claim_within(&path, Duration::from_secs(10));
    let waited = started.elapsed();
    leaving.join().unwrap();

    let (listener, _turn) = mine(found).expect("nobody answers and the turn is free now: the socket is this one's");
    assert!(waited >= Duration::from_millis(100), "it waited for the turn of the one that was leaving: {waited:?}");
    assert!(reaches(&listener, &path));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_turn_that_nobody_gives_up_is_waited_for_a_while_and_not_taken() {
    let dir = folder("hung");
    let path = dir.join("cursio.sock");
    let first = claim(&path).unwrap();
    std::fs::remove_file(&path).unwrap();

    let started = Instant::now();
    assert!(matches!(claim_within(&path, Duration::from_millis(120)), Ok(Claim::Theirs)), "the one that has the turn is not put out");
    assert!(started.elapsed() >= Duration::from_millis(120), "the wait was the whole of what it was given");
    drop(first);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_turn_goes_with_the_server_that_ends_and_the_next_one_has_the_socket() {
    let dir = folder("ends");
    let path = dir.join("cursio.sock");
    let first = claim(&path).unwrap();
    assert!(matches!(first, Claim::Mine { .. }));
    assert!(matches!(claim(&path), Ok(Claim::Theirs)));

    // A server that ends by itself lets go of everything it had and takes its socket away (`run_daemon`'s idle end).
    drop(first);
    let _ = std::fs::remove_file(&path);
    let (listener, _turn) = mine(claim(&path)).expect("the one that held the turn has ended: the next has the socket");
    assert!(reaches(&listener, &path));
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a server that was killed leaves on Windows is the key file of a port that nothing listens on, which the system refuses only after two seconds (it tries three times). A server that
/// waits for the turn of another asks at every turn of its loop whether that one answers, so the wait that it was given (a fraction of those seconds) was two seconds or more.
#[cfg(windows)]
#[test]
fn a_server_that_waits_for_a_turn_is_not_held_by_the_two_seconds_that_a_port_that_nothing_listens_on_takes_to_refuse() {
    let dir = folder("dead-port");
    let path = dir.join("cursio.sock");
    let first = claim(&path).unwrap();
    // The turn is held, and the file names a port that nobody listens on: the first has not bound its socket yet, and an older server left its file.
    crate::os_socket::loopback::leave_a_key_file_of_a_dead_port(&path).unwrap();
    let started = Instant::now();
    let found = claim_within(&path, Duration::from_millis(120));
    let took = started.elapsed();
    drop(first);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(found, Ok(Claim::Theirs)), "the one that has the turn is not put out");
    assert!(took < crate::testkit::slack_for(Duration::from_millis(1500)), "the wait that it was given was 120 ms, and a port that nothing listens on was waited for {took:?}");
}
