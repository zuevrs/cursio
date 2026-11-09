//! Tests only: the lock of a refresh is let go of when it is dropped, whoever else has a copy of its file (fix139, `b420`).
//!
//! A `flock` belongs to the open file description. A program that another thread of the same process starts (a window starts programs all the
//! time, and so do the tests that run beside) is forked first, and the child has a copy of every descriptor that is open until its own `exec`:
//! the lock stayed taken for those milliseconds after the refresh had closed its file, and the next refresh, a moment after the first, was told
//! `Busy` by a lock that nobody used (`goto_words_tests`, red in six of ten runs of its group, green alone). The close-on-exec flag is set
//! already (the standard library opens every file with it) and cannot help: it takes the copy away at the `exec`, which is what is waited for.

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
