//! Tests only: the lock of a refresh is let go of when it is dropped, whoever else has a copy of its file (fix139, `b420`).
//!
//! A `flock` belongs to the open file description. A program that another thread of the same process starts (a window starts programs all the
//! time, and so do the tests that run beside) is forked first, and the child has a copy of every descriptor that is open until its own `exec`:
//! the lock stayed taken for those milliseconds after the refresh had closed its file, and the next refresh, a moment after the first, was told
//! `Busy` by a lock that nobody used (`goto_words_tests`, red in six of ten runs of its group, green alone). The close-on-exec flag is set
//! already (the standard library opens every file with it) and cannot help: it takes the copy away at the `exec`, which is what is waited for.
//!
//! Windows has no `flock`: the lock is a range of the file that its handle locks (`os_socket::try_lock`), and a closed handle lets go of it later than the next refresh may ask, so `Drop for Lock` lets go of it by
//! name. The three tests at the end hold that side: a lock that is held is refused and is free the moment it is dropped, a refresh is told `Busy` while another Cursio is at it and writes nothing, and none is told
//! `Busy` by the one before it. A Unix runs the tests above and none of these.

use super::*;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::os::fd::AsRawFd as _;
#[cfg(unix)]
use std::os::unix::process::CommandExt as _;
#[cfg(unix)]
use std::process::{Command, Stdio};

/// A child of this process that has a copy of `fd` and keeps it for as long as it lives, started by a thread of its own: what any program
/// started at that moment holds until its `exec` (here the flag that closes the copy at the `exec` is taken off, so that the child holds
/// it for as long as the test wants and the test does not depend on how long a fork takes).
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
fn a_lock_that_is_dropped_is_free_for_the_next_taker_though_a_child_forked_meanwhile_holds_a_copy_of_the_file() {
    let scratch = Scratch::new("session-index-lock");
    let dir = scratch.create().to_path_buf();
    let lock = Lock::take(&dir).expect("the lock is free to begin with");
    let mut holder = forked_holding(lock.file.as_raw_fd());
    let refused_while_held = Lock::take(&dir).is_none();
    drop(lock);
    // The next refresh is from another thread, as the window's own refresh is.
    let again = std::thread::spawn({
        let dir = dir.clone();
        move || Lock::take(&dir).is_some()
    })
    .join()
    .expect("the thread that takes the lock again ended");
    let _ = holder.kill();
    let _ = holder.wait();
    assert!(refused_while_held, "a lock that is held is refused to a second taker");
    assert!(again, "the lock was still held after it was dropped: a child that was forked meanwhile has a copy of the file, and the lock stays with the copy");
}

#[cfg(unix)]
#[test]
fn two_refreshes_one_after_the_other_are_never_told_busy_by_the_one_before_it_whoever_forks_between() {
    let scratch = Scratch::new("session-index-lock-refresh");
    let dir = scratch.create().to_path_buf();
    let path = dir.join("index.bin");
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
    for _ in 0..300 {
        for _ in 0..2 {
            if matches!(refresh(&path, &[], 1 << 20, None), Refreshed::Busy) {
                busy += 1;
            }
        }
    }
    forking.store(false, std::sync::atomic::Ordering::SeqCst);
    noise.join().expect("the thread that forks ended");
    assert_eq!(busy, 0, "{busy} of 600 refreshes were told that another Cursio was at it, and none was");
}

/// A lock that is held is refused to a second taker, though the second asks with a handle of its own, and the moment it is dropped it is free for the next, whichever thread asks (the window reads out of its way, in a thread
/// that is not the one before it).
#[cfg(windows)]
#[test]
fn windows_refuses_a_lock_that_is_held_and_has_it_free_for_the_next_taker_the_moment_it_is_dropped() {
    let scratch = Scratch::new("session-index-lock-windows");
    let dir = scratch.create().to_path_buf();
    let lock = Lock::take(&dir).expect("the lock is free to begin with");
    assert!(Lock::take(&dir).is_none(), "a lock that is held is refused to a second taker");
    drop(lock);
    let again = std::thread::spawn({
        let dir = dir.clone();
        move || Lock::take(&dir).is_some()
    })
    .join()
    .expect("the thread that takes the lock again ended");
    assert!(again, "the lock was still held after it was dropped");
}

/// Another Cursio is at the refresh (a lock that this one does not hold): the read is told `Busy`, for the one that keeps the rest of the Threads as well, and writes nothing, so what was saved is as it was; when the other lets go, the next read goes through.
#[cfg(windows)]
#[test]
fn windows_tells_a_refresh_busy_while_another_holds_the_lock_and_writes_nothing_and_the_next_one_goes_through() {
    let scratch = Scratch::new("session-index-busy-windows");
    let dir = scratch.create().to_path_buf();
    let path = dir.join("index.bin");
    let other = Lock::take(&dir).expect("the lock is free to begin with");
    assert!(matches!(refresh(&path, &[], 1 << 20, None), Refreshed::Busy), "another Cursio is at it");
    assert!(matches!(refresh_keeping(&path, &[], 1 << 20, None), Refreshed::Busy), "and the read that keeps the rest of the Threads is told the same");
    assert!(!path.exists(), "a read that was told Busy wrote nothing");
    drop(other);
    let next = refresh(&path, &[], 1 << 20, None);
    assert!(!matches!(next, Refreshed::Busy), "the next read goes through when the other has let go: {next:?}");
}

/// Two refreshes one after the other, as the window makes them (a thread of its own for each), are never told `Busy` by the one before it: the lock of a handle that is closed is let go of later than the next may ask, which
/// is why a lock is let go of by name (`Drop for Lock`).
#[cfg(windows)]
#[test]
fn windows_never_tells_a_refresh_busy_by_the_one_before_it() {
    let scratch = Scratch::new("session-index-lock-refresh-windows");
    let dir = scratch.create().to_path_buf();
    let path = dir.join("index.bin");
    let mut busy = 0;
    for turn in 0..200_u32 {
        // One here and the next in a thread of its own, and so on: the one before it is never in the thread of the one after it.
        let told = if turn.is_multiple_of(2) {
            refresh(&path, &[], 1 << 20, None)
        } else {
            let path = path.clone();
            std::thread::spawn(move || refresh(&path, &[], 1 << 20, None)).join().expect("the thread that refreshes ended")
        };
        if matches!(told, Refreshed::Busy) {
            busy += 1;
        }
    }
    assert_eq!(busy, 0, "{busy} of 200 refreshes were told that another Cursio was at it, and none was");
}
