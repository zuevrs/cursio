//! The thread that reads the keys of the bridge waits for a key with no end, and whoever lends the keys wakes it with a knock (`cli::wait_for_keys`): a Thread
//! that rests has no clock in it, where it woke ten times a second for the life of the Thread to look at whether the keys were lent.

use crate::acp::cli::{Waited, knock, knock_pipe, wait_for_keys};
use std::io::{Read, Write};
use std::os::unix::io::AsRawFd;
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::time::Duration;

/// The keys of a terminal as a pair of sockets: what is written to the second can be read from the first.
fn keyboard() -> (UnixStream, UnixStream) {
    UnixStream::pair().expect("a pair of sockets")
}

#[test]
fn a_wait_with_nothing_half_typed_has_no_end_and_a_knock_wakes_it_once() {
    let (keys, _typed) = keyboard();
    let (read, write) = knock_pipe().expect("a pipe");
    let fd = keys.as_raw_fd();
    let (said, heard) = mpsc::channel();
    let waiting = std::thread::spawn(move || said.send(wait_for_keys(fd, Some(read), false)).unwrap());
    // A wait that had a moment in it (it was a tenth of a second) would have ended by now with nothing: a quiet window, which a slow machine only shortens.
    assert!(heard.recv_timeout(Duration::from_millis(500)).is_err(), "nothing was typed and nothing knocked");
    knock(write);
    assert_eq!(heard.recv().unwrap(), Waited::Again);
    waiting.join().unwrap();
    // What was knocked is thrown away: the next wait (a moment, for a key that is half there) finds nothing.
    assert_eq!(wait_for_keys(fd, Some(read), true), Waited::Quiet);
}

#[test]
fn a_key_that_is_typed_ends_the_wait_and_is_left_to_be_read() {
    let (mut keys, mut typed) = keyboard();
    let (read, _write) = knock_pipe().expect("a pipe");
    typed.write_all(b"a").unwrap();
    assert_eq!(wait_for_keys(keys.as_raw_fd(), Some(read), false), Waited::Typed);
    let mut got = [0_u8; 1];
    keys.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"a");
}

#[test]
fn a_knock_goes_first_when_a_key_is_there_too_and_the_key_is_heard_after_it() {
    let (keys, mut typed) = keyboard();
    let (read, write) = knock_pipe().expect("a pipe");
    typed.write_all(b"a").unwrap();
    knock(write);
    assert_eq!(wait_for_keys(keys.as_raw_fd(), Some(read), false), Waited::Again);
    assert_eq!(wait_for_keys(keys.as_raw_fd(), Some(read), false), Waited::Typed);
}

#[test]
fn many_knocks_are_thrown_away_together_and_a_full_pipe_is_no_trouble() {
    let (keys, _typed) = keyboard();
    let (read, write) = knock_pipe().expect("a pipe");
    // More than a pipe holds (it does not block: the knock that finds it full has one in it already).
    for _ in 0..70_000 {
        knock(write);
    }
    assert_eq!(wait_for_keys(keys.as_raw_fd(), Some(read), false), Waited::Again);
    assert_eq!(wait_for_keys(keys.as_raw_fd(), Some(read), true), Waited::Quiet);
}

#[test]
fn where_no_pipe_could_be_made_the_wait_is_a_moment_and_ends_quiet() {
    let (keys, _typed) = keyboard();
    assert_eq!(wait_for_keys(keys.as_raw_fd(), None, false), Waited::Quiet);
}

#[test]
fn a_key_that_is_half_typed_is_waited_for_a_moment_and_then_it_is_what_it_was() {
    let (keys, _typed) = keyboard();
    let (read, _write) = knock_pipe().expect("a pipe");
    assert_eq!(wait_for_keys(keys.as_raw_fd(), Some(read), true), Waited::Quiet);
}

#[test]
fn a_terminal_that_hangs_up_ends_the_wait_for_the_read_to_say_so() {
    let (mut keys, typed) = keyboard();
    let (read, _write) = knock_pipe().expect("a pipe");
    drop(typed);
    assert_eq!(wait_for_keys(keys.as_raw_fd(), Some(read), false), Waited::Typed);
    let mut got = [0_u8; 1];
    assert_eq!(keys.read(&mut got).unwrap(), 0);
}

#[test]
fn the_pipe_does_not_block_and_is_not_inherited_by_what_the_program_starts() {
    let (read, write) = knock_pipe().expect("a pipe");
    for fd in [read, write] {
        // SAFETY: reads the flags of two descriptors that this test owns.
        let (descriptor, status) = unsafe { (libc::fcntl(fd, libc::F_GETFD), libc::fcntl(fd, libc::F_GETFL)) };
        assert_ne!(descriptor & libc::FD_CLOEXEC, 0, "not inherited");
        assert_ne!(status & libc::O_NONBLOCK, 0, "does not block");
    }
}
