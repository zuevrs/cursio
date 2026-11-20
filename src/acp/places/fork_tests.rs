//! Tests only: a place that is let go of is free for the next turn at once, whoever else has a copy of its file (the same fact as `session_index/lock_tests.rs`).
//!
//! A `flock` belongs to the open file, not to a descriptor. A program that another thread of the process starts (a window starts programs all the time, and
//! so do the tests that run beside) is forked first, and the child has a copy of every descriptor that is open until its own `exec`: closing the file
//! did not end the lock for those milliseconds, and the next turn that asked for a place was told that every place was held by a turn that had ended
//! (`a_turn_holds_its_place_until_it_is_over_and_the_messages_behind_it_go_on_at_once_in_that_place`, red now and then in a run of many tests, green alone).
//! The close-on-exec flag is set already (the standard library opens every file with it) and cannot help: it takes the copy away at the `exec`, which is
//! what is waited for.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::os::fd::AsRawFd as _;
#[cfg(unix)]
use std::os::unix::process::CommandExt as _;
#[cfg(unix)]
use std::process::{Command, Stdio};

/// A child of this process that has a copy of `fd` and keeps it for as long as it lives, started by a thread of its own: what any program started at that
/// moment holds until its `exec` (here the flag that closes the copy at the `exec` is taken off, so that the child holds it for as long as the test wants
/// and the test does not depend on how long a fork takes).
#[cfg(unix)]
fn forked_holding(fd: i32) -> std::process::Child {
    std::thread::spawn(move || {
        let mut command = Command::new("sleep");
        command.arg("120").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        // SAFETY: only `fcntl` runs between fork and exec.
        unsafe {
            command.pre_exec(move || {
                libc::fcntl(fd, libc::F_SETFD, 0);
                Ok(())
            });
        }
        command.spawn().expect("the stand-in for another thread's program started")
    })
    .join()
    .expect("the thread that forks ended")
}

#[cfg(unix)]
#[test]
fn a_place_that_is_let_go_of_is_free_for_the_next_turn_though_a_child_forked_meanwhile_holds_a_copy_of_its_file() {
    let scratch = Scratch::new("places-forked");
    let dir = scratch.create().to_path_buf();
    let Asked::Free(place) = take(&dir, 1, false) else { panic!("the one place is free to begin with") };
    let mut holder = forked_holding(place._file.as_raw_fd());
    let refused_while_held = matches!(take(&dir, 1, false), Asked::Full { working: 1 });
    drop(place);
    let again = take(&dir, 1, false);
    let _ = holder.kill();
    let _ = holder.wait();
    assert!(refused_while_held, "a place that is held is refused to a second turn");
    assert!(
        matches!(again, Asked::Free(_)),
        "the place was still held after its turn let go of it: a child that was forked meanwhile has a copy of the file, and the lock stays with the copy"
    );
}

#[cfg(unix)]
#[test]
fn a_place_that_is_asked_for_and_let_go_of_again_and_again_is_never_told_held_by_the_one_before_it_whoever_forks_between() {
    let scratch = Scratch::new("places-forked-noise");
    let dir = scratch.create().to_path_buf();
    let forking = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    // A thread that starts a short program again and again, as the rest of a test binary does while this one runs.
    let noise = std::thread::spawn({
        let forking = forking.clone();
        move || {
            while forking.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = Command::new("true").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
            }
        }
    });
    let mut busy = 0;
    for _ in 0..2000 {
        match take(&dir, 1, false) {
            Asked::Free(place) => drop(place),
            _ => busy += 1,
        }
    }
    forking.store(false, std::sync::atomic::Ordering::SeqCst);
    noise.join().expect("the thread that forks ended");
    assert_eq!(busy, 0, "{busy} of 2000 turns were told that a place was held, and each time the turn before it had let it go");
}
