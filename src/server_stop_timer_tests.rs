//! The thread that times the trailing looks of the stop-watches (`run_stop_timer`) does not keep its server alive for ever. It waits for the next look that is due on
//! any pane, and for as long as no pane has one it waited with no end: and it held an `Arc` of the server through all of that wait, so a server that a window made for
//! itself (`embedded()`) and on which a look was ever timed was never let go of, and the plugin host that it started never ended with it (`server_watch_tests.rs` says the
//! same of the loop that looks at the panes). Nor does it wake for nothing: with no look to come it ends, and the next look that is scheduled starts it again, so a
//! server that has had one look timed in all its life does not wake its process once a second for the rest of it.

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
    // As `embedded()` makes one, with no window. A look that is due now starts the timer thread: it takes the look, finds no pane of that number, and ends, for
    // there is no look left to wait for, and it takes its hold of the server with it.
    let server = Server::new(false);
    let held = Arc::downgrade(&server);
    server.schedule_stop_watch(1, Instant::now());
    assert!(
        waited_for(|| lock(&server.stop_timer).due.is_empty() && Arc::strong_count(&server) == 1),
        "the timer thread took the look that was due and let the server go"
    );
    drop(server);
    assert!(waited_for(|| held.upgrade().is_none()), "the server is let go of once nobody else holds it");
}

#[test]
fn a_timer_thread_with_no_look_to_wait_for_ends_and_the_next_look_starts_another() {
    // Two looks that are due at once in turn, as the panes of a window ask for them: each is taken by a thread, and after each there is none, so the thread is gone,
    // `running` says so, and the second look has a thread of its own again. A thread that stayed to wake each second would leave `running` set.
    let server = Server::new(false);
    for pane in [1_u32, 2] {
        server.schedule_stop_watch(pane, Instant::now());
        assert!(
            waited_for(|| {
                let timer = lock(&server.stop_timer);
                timer.due.is_empty() && !timer.running
            }),
            "look {pane} was taken and its thread ended with nothing more to wait for"
        );
    }
}

#[test]
fn a_look_that_could_not_get_a_thread_leaves_the_next_look_to_ask_again() {
    // The system has no thread to give for the first look. `running` says what the start gave, so it stays clear, and the second look makes the thread, which takes both.
    let server = Server::new(false);
    {
        let _refused = threads::refuse("pane stop watches");
        server.schedule_stop_watch(1, Instant::now());
    }
    assert!(!lock(&server.stop_timer).running, "no thread was made, and none is said to run");
    server.schedule_stop_watch(2, Instant::now());
    assert!(
        waited_for(|| {
            let timer = lock(&server.stop_timer);
            timer.due.is_empty() && !timer.running
        }),
        "the thread of the second look took the looks that were due"
    );
}

#[test]
fn a_timer_thread_that_dies_of_a_panic_leaves_the_next_look_to_start_another() {
    // A look that panics ends the thread while `running` is set: the look that is scheduled next would find one running and start none, for the rest of the server's life.
    let server = Server::new(false);
    lock(&server.stop_timer).running = true;
    let held = Arc::downgrade(&server);
    let dead = std::thread::spawn(move || {
        let _dies = clears_when_it_dies(held);
        panic!("a look failed in the middle");
    })
    .join();
    assert!(dead.is_err(), "the thread panicked");
    assert!(!lock(&server.stop_timer).running, "the next look starts a thread of its own");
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
