//! The loop of the standalone server that takes connections (`serve_connections`) rests after an accept that failed. An accept that fails because the system has no
//! descriptor to give is made again at once and fails again at once, and the loop that did not rest between was a processor spent on nothing for as long as it lasted.

use super::*;
use std::io::{Error, ErrorKind};

fn failures(count: usize) -> Vec<std::io::Result<UnixStream>> {
    (0..count).map(|_| Err(Error::from(ErrorKind::OutOfMemory))).collect()
}

#[test]
fn an_accept_that_fails_again_and_again_is_rested_between_and_the_connection_after_it_is_served() {
    let (theirs, _ours) = UnixStream::pair().expect("a pair of ends");
    let mut incoming = failures(30);
    incoming.push(Ok(theirs));
    let (mut served, mut rests) = (0, Vec::new());
    serve_connections(incoming.into_iter(), |_| served += 1, |how_long| rests.push(how_long)).expect("thirty failures in a row do not end the loop");
    assert_eq!(served, 1, "the connection that came after the failures is served");
    assert_eq!(rests.len(), 30, "every failed accept is rested after");
    assert!(rests.iter().all(|rest| !rest.is_zero() && *rest <= Duration::from_secs(5)), "{rests:?}");
    assert!(rests.windows(2).all(|pair| pair[0] <= pair[1]), "the rests do not get shorter while the failures go on: {rests:?}");
    let total: Duration = rests.iter().sum();
    assert!(total >= Duration::from_secs(10), "thirty failures in a row are not thirty looks in a moment: {total:?}");
}

#[test]
fn a_connection_that_is_taken_ends_the_run_of_failures() {
    let mut incoming = failures(3);
    for _ in 0..2 {
        let (theirs, _ours) = UnixStream::pair().expect("a pair of ends");
        incoming.push(Ok(theirs));
    }
    incoming.extend(failures(2));
    let mut rests = Vec::new();
    serve_connections(incoming.into_iter(), |_| {}, |how_long| rests.push(how_long)).expect("a few failures do not end the loop");
    assert_eq!(rests.len(), 5);
    assert_eq!(rests[3], rests[0], "the first failure after a connection is rested for as short as the first of all: {rests:?}");
    assert!(rests[0] < rests[2], "{rests:?}");
}

/// A listener that fails on every call (its socket is gone, or the folder of it): the loop that takes its connections has none to take, and a daemon that goes on resting between
/// failures for ever is a process that is up and serves nobody, while whoever started it waits for it to say so. It ends, and its caller is told why.
#[test]
fn a_listener_that_fails_every_call_ends_the_loop_after_fifty_failures_in_a_row_and_says_why() {
    let asked = std::cell::Cell::new(0usize);
    let endless = (0..1000).map(|_| {
        asked.set(asked.get() + 1);
        Err::<UnixStream, _>(Error::other("the listener is gone"))
    });
    let mut rests = Vec::new();
    let ended = serve_connections(endless, |_| panic!("a listener that fails every call has no connection to serve"), |how_long| rests.push(how_long));
    let error = ended.expect_err("the loop ends with the error of the listener once it has failed fifty times in a row");
    assert_eq!(asked.get(), 50, "it does not ask a listener that has failed fifty times in a row again");
    assert_eq!(rests.len(), 49, "it rests between the calls and not after the last: {rests:?}");
    assert!(rests.iter().all(|rest| !rest.is_zero() && *rest <= Duration::from_secs(5)), "{rests:?}");
    assert!(rests.windows(2).all(|pair| pair[0] <= pair[1]), "the rests do not get shorter while the failures go on: {rests:?}");
    assert_eq!(rests.last(), Some(&Duration::from_secs(5)), "the rests double up to five seconds and stay there: {rests:?}");
    let said = crate::io_words::why(&error);
    assert!(said.contains("the listener is gone"), "the end says what the listener said: {said}");
    assert!(said.contains("50"), "the end says how many failures it was: {said}");
}

/// Forty-nine failures, a connection, and forty-nine more are no run of fifty: only the ones in a row are counted.
#[test]
fn failures_that_a_connection_parts_are_not_counted_together() {
    let mut incoming = failures(49);
    let (theirs, _ours) = UnixStream::pair().expect("a pair of ends");
    incoming.push(Ok(theirs));
    incoming.extend(failures(49));
    let mut served = 0;
    serve_connections(incoming.into_iter(), |_| served += 1, |_| {}).expect("two runs of forty-nine are not a run of fifty");
    assert_eq!(served, 1);
}
