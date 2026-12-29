//! A clone of a connection of the loopback socket is the same connection as a clone of a Unix socket is: what is set on one handle (the time that a read waits) is set on the other, whichever
//! of the two was made first. Windows gives a clone made by the system (`WSADuplicateSocket`) a copy of the options of the socket and not the socket's own, so a read on the clone of a
//! stream that was given a timeout after it was cloned waited for ever (the line of the command line, `Line::over`, reads on a clone that it made after the timeout was set).

use super::loopback;
use crate::testkit::scratch::Scratch;
use std::io::Read;
use std::time::{Duration, Instant};

/// A connection that a client made to a listener, with the listener and the folder that holds its file kept for as long as the test goes.
struct Connected {
    client: loopback::Stream,
    _served: loopback::Stream,
    _listener: loopback::Listener,
    _scratch: Scratch,
}

/// A client and the end that was served, or none where the place does not let a program listen on a port (said as `SKIPPED`, as the other tests of the socket do).
fn connected(folder: &str) -> Option<Connected> {
    let scratch = Scratch::new(folder);
    let name = scratch.create().join("server.json");
    let listener = match loopback::Listener::bind(&name) {
        Ok(listener) => listener,
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            println!("SKIPPED: this place does not let a program listen on a port ({error})");
            return None;
        }
        Err(error) => panic!("a listener can be made in a test's folder: {error}"),
    };
    let client = loopback::Stream::connect(&name).expect("a client of the listener");
    let (served, _) = listener.accept().expect("the client that said the key");
    Some(Connected { client, _served: served, _listener: listener, _scratch: scratch })
}

/// What a read of one byte on `stream` came to and how long it took, or none if it did not end within `wait`. The far end says nothing, so a read that ends is one that was given a
/// timeout. It is made on a thread of its own, so that a read that never ends fails the test and does not hang it (the thread is left to the end of the process).
fn read_within(stream: loopback::Stream, wait: Duration) -> Option<(std::io::Result<usize>, Duration)> {
    let (told, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let began = Instant::now();
        let mut one = [0_u8; 1];
        let read = (&stream).read(&mut one);
        let _ = told.send((read, began.elapsed()));
    });
    heard.recv_timeout(wait).ok()
}

/// The error of a read that its timeout cut short, on every system (a Unix says `WouldBlock`, Windows `TimedOut`).
fn is_a_timeout(read: &std::io::Result<usize>) -> bool {
    matches!(read, Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut))
}

#[test]
fn a_timeout_that_is_given_to_a_stream_after_it_was_cloned_is_the_clones_too() {
    let Some(pair) = connected("os-socket-clone-after") else { return };
    let copy = pair.client.try_clone().expect("a clone");
    pair.client.set_read_timeout(Some(Duration::from_millis(100))).expect("a timeout");
    let (read, took) = read_within(copy, Duration::from_secs(5)).expect("a read on the clone ends when the stream was given a timeout: it waits for ever");
    assert!(is_a_timeout(&read), "{read:?}");
    assert!(took < Duration::from_secs(3), "the timeout was a tenth of a second: {took:?}");
}

#[test]
fn a_timeout_that_was_given_to_a_stream_before_it_was_cloned_is_the_clones_too() {
    let Some(pair) = connected("os-socket-clone-before") else { return };
    pair.client.set_read_timeout(Some(Duration::from_millis(100))).expect("a timeout");
    let copy = pair.client.try_clone().expect("a clone");
    let (read, took) = read_within(copy, Duration::from_secs(5)).expect("a read on the clone ends when the stream was given a timeout: it waits for ever");
    assert!(is_a_timeout(&read), "{read:?}");
    assert!(took < Duration::from_secs(3), "the timeout was a tenth of a second: {took:?}");
}

#[test]
fn a_timeout_that_is_taken_away_from_a_stream_is_taken_from_the_clone_too() {
    let Some(pair) = connected("os-socket-clone-away") else { return };
    pair.client.set_read_timeout(Some(Duration::from_millis(100))).expect("a timeout");
    let copy = pair.client.try_clone().expect("a clone");
    pair.client.set_read_timeout(None).expect("no timeout");
    // With no timeout the read waits: it is not ended within what the timeout of a tenth of a second would have ended it in.
    assert!(read_within(copy, Duration::from_millis(1000)).is_none(), "a read on the clone ended though its stream was given no timeout");
}
