//! The loop that looks at the panes (`watch_panes`, started by `start_watching`) does not keep its server alive. A server that a window made for
//! itself (`embedded()`: one for each window of a test, and the app's own when no standalone server is wanted) is held by the thread that serves
//! its window and by the threads of its panes; once the last of those has ended nothing is to hold it, `Drop for Server` runs, and the plugin host
//! that it started ends with it. While the loop held an `Arc` of its own that day never came: each such server left the loop and the plugin host
//! in the process for good (the 548 tests of the chat's window left 1,231 threads of the two kinds in one process).

use super::*;

/// How many looks `waited_for` takes, 50 ms apart. A count and not a stretch of the clock: a process that is not run for seconds is late to look,
/// and the thread that it waits for is late with it, so the count cannot run out before that thread has had its turn.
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

/// Whether the plugin host of a server still takes what it is sent: `fence` says false only when the host's thread has ended, and for a plugin
/// that is not there it asks nothing of anyone.
fn host_runs(host: &crate::plugin_host::Handle, token: u64) -> bool {
    host.fence("no-such-plugin", "no-such-language", "", token)
}

#[test]
fn a_server_that_nobody_holds_is_let_go_of_and_the_plugin_host_it_started_ends_with_it() {
    // As `embedded()` makes one, with no window: the plugin host, then the loop that looks at the panes.
    let server = Server::new(false);
    let host = server.plugin_host();
    start_watching(&server);
    let held = Arc::downgrade(&server);
    assert!(host_runs(&host, 1), "the plugin host runs while its server is held");
    drop(server);
    assert!(waited_for(|| held.upgrade().is_none()), "the server is let go of once nobody holds it: the loop that looks at the panes keeps no `Arc`");
    assert!(waited_for(|| !host_runs(&host, 2)), "`Drop for Server` shut the plugin host down, and its thread ended");
}

#[test]
fn the_loop_that_looks_at_the_panes_ends_when_its_server_is_gone() {
    // On a thread of its own, so that a loop that never ends fails this test and does not hang it: the loop sleeps for its first look, finds no
    // server (a `Weak` that was never given one) and returns.
    let (ended, over) = mpsc::channel();
    std::thread::spawn(move || {
        watch_panes(std::sync::Weak::new(), None);
        let _ = ended.send(());
    });
    assert!(waited_for(|| over.try_recv().is_ok()), "the loop returned when there was no server to look for");
}