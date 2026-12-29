//! What a window that takes nothing does to a pane that it asks for. `attach` queues the picture of the pane under the pane's lock, and a queue that is full is waited for (`Client::send`: the other frames of a window
//! wait for room, only the output of a pane that prints is let go of, `Lag`). So a window whose line is dead holds the pane, and with it the program that prints and every other window, for as long as that wait is,
//! and the wait has an end: ten seconds, and the window is cut. What these pin is the end and the way out of it: the pane is free as soon as the window is cut, the cut window is not one of those that the pane is printed to,
//! it is not waited for again, and a window that works is shown the pane at once. The panes are the server's test panes (no program, no terminal), as in `server_lag_tests.rs`.

use super::light_tests::{pane_of, window};
use super::*;

/// The number of the pane of this test: unusual, for the stores that a pane is keyed in are shared by every test of the binary.
const PANE: u32 = 74_400;

/// How many pictures of a pane a window's queue holds.
fn pictures_in(queue: &mpsc::Receiver<Frame>) -> usize {
    queue
        .try_iter()
        .filter(|frame| {
            let mut bytes = &frame[..];
            matches!(wire::read_raw(&mut bytes).ok().and_then(|raw| raw.into_outgoing().ok()), Some(wire::Outgoing::Snapshot { .. }))
        })
        .count()
}

#[test]
fn a_window_that_takes_nothing_holds_a_pane_for_as_long_as_a_send_waits_and_is_then_cut_and_the_pane_goes_on() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, PANE, 100, 24, 6);
    server.print_test_pane(PANE, "before\r\n");
    // A window whose queue is full and whose line nobody reads: its picture cannot be queued.
    let (stuck, _never_read) = window(1);
    while stuck.out.try_send(Arc::new(vec![1, 2, 3])).is_ok() {}

    let attaching = {
        let (server, stuck) = (server.clone(), stuck.clone());
        std::thread::Builder::new()
            .name("the stuck window asks for the pane".into())
            .spawn(move || {
                let began = Instant::now();
                server.attach(&stuck, PANE, None);
                began.elapsed()
            })
            .expect("a thread")
    };
    std::thread::sleep(Duration::from_millis(300));
    assert!(pane.inner.try_lock().is_err(), "the pane is held while the picture of it waits for room in the queue of the window");
    assert!(stuck.alive.load(Ordering::Acquire), "a window that has waited for a moment is not cut");

    let waited = attaching.join().expect("the window's ask ended");
    assert!(waited >= Duration::from_secs(10), "the window was cut after {waited:?}, before the time that a send waits");
    assert!(waited < crate::testkit::slack_for(Duration::from_secs(13)), "the pane was held for {waited:?}");
    assert!(!stuck.alive.load(Ordering::Acquire), "a window that took nothing for that long is cut");
    assert!(lock(&pane.inner).subscribers.is_empty(), "and it is not one of the windows that the pane is printed to");

    // The pane is free at once, and a window that works is shown it.
    let (healthy, heard) = window(2);
    let began = Instant::now();
    server.attach(&healthy, PANE, None);
    server.print_test_pane(PANE, "after\r\n");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "the pane was still held after the window was cut: {:?}", began.elapsed());
    assert_eq!(pictures_in(&heard), 1, "the window that works was sent the picture of the pane");

    // A window that is cut is not waited for again: what it asks of the pane is dropped at once.
    let began = Instant::now();
    server.attach(&stuck, PANE, None);
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(1)), "the cut window was waited for again: {:?}", began.elapsed());
    assert!(lock(&pane.inner).subscribers.iter().all(|other| other.id != stuck.id), "and it is not put among the windows that look at the pane");
}
