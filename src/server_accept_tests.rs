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
    serve_connections(incoming.into_iter(), |_| served += 1, |how_long| rests.push(how_long));
    assert_eq!(served, 1, "the connection that came after the failures is served");
    assert_eq!(rests.len(), 30, "every failed accept is rested after");
    assert!(rests.iter().all(|rest| !rest.is_zero() && *rest <= Duration::from_secs(1)), "{rests:?}");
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
    serve_connections(incoming.into_iter(), |_| {}, |how_long| rests.push(how_long));
    assert_eq!(rests.len(), 5);
    assert_eq!(rests[3], rests[0], "the first failure after a connection is rested for as short as the first of all: {rests:?}");
    assert!(rests[0] < rests[2], "{rests:?}");
}
