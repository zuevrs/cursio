use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

#[test]
fn a_cold_start_waits_two_milliseconds_at_a_time_not_twenty_five() {
    assert_eq!(connect_pause(0), Duration::ZERO);
    for attempt in 1..=50 {
        assert_eq!(connect_pause(attempt), Duration::from_millis(2), "attempt {attempt}");
    }
    for attempt in 51..CONNECT_LOOKS {
        assert_eq!(connect_pause(attempt), Duration::from_millis(25), "attempt {attempt}");
    }
    let total: Duration = (0..CONNECT_LOOKS).map(connect_pause).sum();
    let old = Duration::from_secs(3);
    assert!(
        total >= Duration::from_millis(2_700) && total <= Duration::from_millis(3_300),
        "total wait {total:?} is not within 10% of {old:?}",
    );

    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = PathBuf::from(format!(
        "/tmp/cursio-conn-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed),
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let probe = dir.join("probe.sock");
    match UnixListener::bind(&probe) {
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            println!("SKIPPED: a_cold_start_waits_two_milliseconds_at_a_time_not_twenty_five: sandbox refuses unix socket bind ({error})");
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        Ok(listener) => {
            drop(listener);
            let _ = std::fs::remove_file(&probe);
        }
        Err(error) => panic!("probe bind failed: {error}"),
    }

    // The schedule, counted and not slept: the socket appears once 10 ms of pauses have gone by, and it must be joined by 20 ms of them
    // (at 25 ms a pause it would be joined at 25). How fast a machine starts a thread has no part in it.
    let path = dir.join("counted.sock");
    let (mut waited, mut listener) = (Duration::ZERO, None);
    let stream = wait_for_socket_with(&path, |pause| {
        waited += pause;
        if waited >= Duration::from_millis(10) && listener.is_none() {
            listener = Some(UnixListener::bind(&path).unwrap());
        }
    });
    drop(stream.expect("the socket that appeared is joined"));
    assert!(waited >= Duration::from_millis(10) && waited <= Duration::from_millis(20), "a socket appearing after 10 ms was joined after {waited:?} of pauses (expected 10 to 20 ms)");

    // The real wait, with real sleeps: a socket that appears a moment late is joined. No time is measured, the wait's own three seconds
    // bound it.
    let path = dir.join("slept.sock");
    let listen_path = path.clone();
    let handle = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(10));
        let listener = UnixListener::bind(&listen_path).unwrap();
        let _ = listener.accept();
    });
    drop(wait_for_socket(&path).expect("a socket that appears after 10 ms is joined"));
    handle.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
