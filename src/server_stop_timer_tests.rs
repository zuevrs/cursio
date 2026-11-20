//! The thread that times the trailing looks of the stop-watches (`run_stop_timer`) does not keep its server alive for ever. It waits for the next look that is due on
//! any pane, and for as long as no pane has one it waited with no end: and it held an `Arc` of the server through all of that wait, so a server that a window made for
//! itself (`embedded()`) and on which a look was ever timed was never let go of, and the plugin host that it started never ended with it (`server_watch_tests.rs` says the
//! same of the loop that looks at the panes).

use super::*;

/// How many looks `waited_for` takes, 50 ms apart. A count and not a stretch of the clock: a process that is not run for seconds is late to look, and the thread that
/// it waits for is late with it, so the count cannot run out before that thread has had its turn.
const LOOKS: u32 = 100;

/// Whether `done` became true within `LOOKS` looks, or at one more after the last.
fn waited_for(mut done: impl FnMut() -> bool) -> bool {
    for _ in 0..LOOKS {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    done()
}

#[test]
fn a_server_that_nobody_holds_is_let_go_of_after_a_look_was_timed_on_it() {
    // As `embedded()` makes one, with no window. A look that is due now starts the timer thread: it takes the look, finds no pane of that number, and goes to wait for
    // the next one, with the server in its hand.
    let server = Server::new(false);
    let held = Arc::downgrade(&server);
    server.schedule_stop_watch(1, Instant::now());
    assert!(
        waited_for(|| lock(&server.stop_timer).due.is_empty() && Arc::strong_count(&server) == 2),
        "the timer thread took the look that was due and holds the server"
    );
    drop(server);
    assert!(waited_for(|| held.upgrade().is_none()), "the server is let go of once nobody else holds it: the timer thread holds it for a wait of a second at the most");
}

#[test]
fn a_look_that_is_due_later_is_waited_for_in_pieces_so_that_the_server_is_let_go_of_meanwhile() {
    // The same, with the next look a minute away: it is waited for in pieces of a second, and the server is let go of at the end of the first, not at the end of the minute.
    let server = Server::new(false);
    let held = Arc::downgrade(&server);
    server.schedule_stop_watch(1, Instant::now() + Duration::from_secs(60));
    assert!(waited_for(|| Arc::strong_count(&server) == 2), "the timer thread holds the server while it waits");
    drop(server);
    assert!(waited_for(|| held.upgrade().is_none()), "the server is let go of while the look is still a minute away");
}
