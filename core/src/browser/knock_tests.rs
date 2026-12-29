//! A host that nobody speaks to sleeps until somebody knocks on its socket: it is not woken by a clock fifty times in a second, for as long as its idle
//! time (30 minutes by default) is. What is held here is the two things that make it so: a wait that ends at a knock, however long it was told to
//! wait, and a look at the browser and at the idle time that comes once a second and no later than the end of the idle time. No clock is read.

use super::*;

#[test]
fn a_host_that_is_left_alone_looks_once_a_second_and_never_past_the_end_of_its_idle_time() {
    let minute = Duration::from_secs(60);
    assert_eq!(sleep_for(30 * minute, Duration::ZERO), LOOK_EVERY, "left alone for a long time to come");
    assert_eq!(sleep_for(30 * minute, 29 * minute), LOOK_EVERY, "a minute is more than a look");
    assert_eq!(sleep_for(30 * minute, 30 * minute - Duration::from_millis(500)), Duration::from_millis(500), "half a second is left of it");
    assert_eq!(sleep_for(minute, 2 * minute), Duration::from_millis(1), "past it: the next look ends it, and there is no wait of nothing");
    assert_eq!(sleep_for(Duration::MAX, Duration::ZERO), LOOK_EVERY, "an idle time that no clock can count is the same as a long one");
    assert!(LOOK_EVERY >= Duration::from_millis(500), "a look at the clock fifty times in a second is what this replaced");
}

/// A listener of the host's kind, at the place of a profile of its own.
#[cfg(unix)]
fn listening(profile: &str) -> (std::os::unix::net::UnixListener, PathBuf) {
    std::fs::create_dir_all(data_for(profile)).expect("the folder of the profile");
    let path = socket_for(profile);
    let listener = crate::peer::bind_private(&path).expect("the socket of a host");
    listener.set_nonblocking(true).expect("a socket that does not wait");
    (listener, path)
}

#[cfg(unix)]
#[test]
fn a_wait_for_a_knock_ends_at_the_knock_whatever_time_it_was_given() {
    let (listener, path) = listening("knock");
    // Nobody is there: the wait is over when its time is, and says so.
    assert!(!wait_for_a_knock(&listener, Duration::from_millis(1)));
    assert!(listener.accept().is_err(), "nothing was taken");
    // A client is there before the host looks: an hour is not waited for, and the client is the one that comes in.
    let client = UnixStream::connect(&path).expect("a client");
    assert!(wait_for_a_knock(&listener, Duration::from_secs(3600)));
    let (mut taken, _) = listener.accept().expect("the client that knocked");
    drop(client);
    let _ = taken.set_nonblocking(false);
    assert!(stream::read_line(&mut taken, MOST_COMMAND).is_err(), "it said nothing: the line of it is the end");
}

#[cfg(unix)]
#[test]
fn a_stop_that_was_said_wakes_a_host_that_sleeps_for_the_next_look() {
    let (listener, path) = listening("knock_stop");
    let woken = std::thread::scope(|scope| {
        scope.spawn(|| knock_at(&path));
        // The knock may come before or after the host starts to wait, and the wait of an hour ends either way.
        wait_for_a_knock(&listener, Duration::from_secs(3600))
    });
    assert!(woken, "the knock of its own woke it");
}
