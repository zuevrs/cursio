//! A session that a test makes of its own (`Session::connect(false)`: a server inside the process) is closed when the thread of the test ends.
//! It has no end of its own, so each one used to leave the threads of its reading, its writing and its server in the process for good: the
//! 548 tests of the chat's window left 3,654 of them in one process, where a process may have 4,096, and a run of many tests in one process
//! died of `spawn` saying "Resource temporarily unavailable" (the single-process gates of 2026-10-22).

use super::*;

#[test]
fn a_session_that_a_test_made_is_closed_when_the_thread_of_the_test_ends_and_the_thread_that_reads_for_it_ends_too() {
    // The thread stands for a test (libtest runs each test on a thread of its own); the session is handed out of it, so that what the end of
    // the thread did to the session can be seen.
    let made = std::thread::Builder::new()
        .name("a test".into())
        .spawn(|| {
            let session = Session::connect(false).expect("a server inside the test");
            assert!(!session.shared.closed.load(Ordering::Acquire), "a session is open while the test that made it runs");
            session
        })
        .expect("a thread")
        .join()
        .expect("the thread of the test");
    assert!(made.shared.closed.load(Ordering::Acquire), "the session of a test that has ended was left open, with its threads");
    // The thread that reads for a session holds its shared state until it ends: when this is the only holder left, that thread has ended.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while Arc::strong_count(&made.shared) > 1 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(Arc::strong_count(&made.shared), 1, "the thread that reads for the session of a test that has ended did not end");
}
