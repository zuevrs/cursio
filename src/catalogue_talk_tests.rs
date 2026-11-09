//! The end of the handshake (`talk_within`): what a program printed is read before its end is believed. A program that prints its
//! usage and goes is told by that line (`Reply::NotAcp`) and not as one that ended without a word, whichever of the two is noticed
//! first: that it has gone (a write to its input is refused, or the child is seen to have exited) or the line it printed (the thread
//! that reads its output may run late). These tests give the code the order of events directly, so none of them waits on how fast a
//! program starts.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use std::os::fd::{FromRawFd, OwnedFd};
#[cfg(unix)]
use std::os::unix::process::CommandExt as _;

#[cfg(unix)]
type Gone = (std::process::Child, std::process::ChildStdin, libc::pid_t);

/// A pipe whose two ends close when a program is started, so that no program started later keeps a copy of either.
#[cfg(unix)]
fn pipe() -> (OwnedFd, OwnedFd) {
    let mut ends = [0 as libc::c_int; 2];
    // SAFETY: `ends` has room for the two descriptors that `pipe` makes.
    assert_eq!(unsafe { libc::pipe(ends.as_mut_ptr()) }, 0, "no pipe");
    for end in ends {
        // SAFETY: `end` is the descriptor of a pipe that was just made.
        unsafe { libc::fcntl(end, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    // SAFETY: `pipe` made the two and nothing else owns them.
    unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) }
}

/// A program that is already gone: nothing reads its input any more, so a write to it is refused, as it is for one that printed its
/// usage and exited before it was spoken to. Made as `talk_within` makes one (a group of its own).
#[cfg(unix)]
fn gone() -> Gone {
    gone_held(Duration::ZERO)
}

/// `gone`, and something else holds a copy of the read end of its input for `held` after the program has ended: a thread of the test,
/// which is what the fork of another test is for a moment, between its fork and its exec, when it has every descriptor that the
/// process has. While a copy is held a write to the program is not refused.
#[cfg(unix)]
fn gone_held(held: Duration) -> Gone {
    let (read, write) = pipe();
    let mut command = Command::new("true");
    command.stdin(Stdio::from(read.try_clone().unwrap())).stdout(Stdio::null()).stderr(Stdio::null());
    // SAFETY: only `setsid`, which is async-signal-safe, runs between fork and exec.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let child = command.spawn().unwrap();
    // The command's own copy of the read end goes with it: the program has one, and the thread has the other.
    drop(command);
    std::thread::spawn(move || {
        std::thread::sleep(held);
        drop(read);
    });
    let stdin = std::process::ChildStdin::from(write);
    let pid = child.id() as libc::pid_t;
    let until = Instant::now() + Duration::from_secs(60);
    while !has_exited_unreaped(pid) {
        assert!(Instant::now() < until, "`true` did not end");
        std::thread::sleep(Duration::from_millis(5));
    }
    // It has ended, but a write to it is refused only when no copy of the read end is left, and the helper promises that state. The
    // write is what is asked, and not `poll`, which says it differently by kernel (POLLERR on Linux; on macOS 26 POLLHUP, and only when
    // POLLOUT is asked for). A byte written while a copy is held is harmless: nobody reads it.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while (&stdin).write(&[0]).is_ok() {
        assert!(Instant::now() < until, "something still holds the read end of its input");
        std::thread::sleep(Duration::from_millis(5));
    }
    (child, stdin, pid)
}

/// What `converse` makes of a program that printed its usage and went: its line, and the program ended and reaped on the way.
#[cfg(unix)]
fn says_its_usage_and_goes((mut child, mut stdin, pid): Gone) {
    let (out, said) = mpsc::channel();
    out.send(Some("usage: says [options]".to_string())).unwrap();
    out.send(None).unwrap();
    let (_errors_end, errors) = mpsc::channel();
    let heard = Heard { out: said, errors };
    let mut reaped = false;
    let reply = converse(&mut stdin, &heard, Duration::from_secs(10), &mut child, pid, &mut reaped);
    assert_eq!(reply, Reply::NotAcp("usage: says [options]".into()), "its input was shut, but its output had a line");
    assert!(reaped, "it was ended and reaped on the way");
}

#[cfg(unix)]
#[test]
fn a_program_that_printed_its_usage_and_went_before_it_was_spoken_to_is_told_by_that_line() {
    says_its_usage_and_goes(gone());
}

/// b159: the first test saw `reaped` false once in a whole-suite run. When another test of the process holds a copy of the read end of
/// the program's input (its fork, before its exec), the write to it is not refused, so `converse` reads the usage line and returns
/// `NotAcp` from the arm of an output that ended, which does not end the program (`talk_within` does, after it). The program is as gone
/// as it was; what the helper owed the test was that nothing holds a copy, which it did not wait for.
#[cfg(unix)]
#[test]
fn a_copy_of_its_input_that_something_else_holds_for_a_moment_does_not_change_what_the_test_sees() {
    says_its_usage_and_goes(gone_held(Duration::from_millis(300)));
}

#[cfg(unix)]
#[test]
fn a_program_that_went_with_nothing_on_its_output_is_still_told_as_an_end_with_its_code_and_its_error_line() {
    let (mut child, mut stdin, pid) = gone();
    let (out, said) = mpsc::channel();
    out.send(None).unwrap();
    let (errors_end, errors) = mpsc::channel();
    errors_end.send("no such thing\n".to_string()).unwrap();
    let heard = Heard { out: said, errors };
    let mut reaped = false;
    let reply = converse(&mut stdin, &heard, Duration::from_secs(10), &mut child, pid, &mut reaped);
    assert_eq!(reply, Reply::Ended { code: Some(0), printed: "no such thing".into() });
    assert!(reaped);
}

#[cfg(unix)]
#[test]
fn a_line_that_the_reader_is_late_with_is_still_read_before_the_end_is_believed() {
    let (mut child, stdin, pid) = gone();
    let (out, said) = mpsc::channel();
    let (_errors_end, errors) = mpsc::channel();
    let heard = Heard { out: said, errors };
    // The child has gone and the reader runs more than half a second later, longer than the 270 ms that the wait once gave it
    // (20 ms, 50 ms and 200 ms of waiting to hear).
    let reader = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(600));
        out.send(Some("usage: says [options]".to_string())).unwrap();
        out.send(None).unwrap();
    });
    let mut printed = String::new();
    let waited = wait_for_answer(&heard, 1, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10)), &mut printed, pid);
    assert!(matches!(waited, Wait::Closed), "its output ended");
    assert_eq!(printed, "usage: says [options]");
    reader.join().unwrap();
    drop(stdin);
    let _ = child.wait();
}

#[cfg(unix)]
#[test]
fn something_else_that_holds_the_pipe_open_is_given_up_on_and_does_not_hold_the_check() {
    let (mut child, stdin, pid) = gone();
    // The sender is kept and says nothing: what holds the output of a program that has gone, in a session of its own.
    let (_held, said) = mpsc::channel();
    let (_errors_end, errors) = mpsc::channel();
    let heard = Heard { out: said, errors };
    let started = Instant::now();
    let mut printed = String::new();
    let waited = wait_for_answer(&heard, 1, Instant::now() + Duration::from_secs(60), &mut printed, pid);
    assert!(matches!(waited, Wait::Closed));
    assert_eq!(printed, "");
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(60)), "{:?}: the wait for what a gone program printed has an end", started.elapsed());
    drop(stdin);
    let _ = child.wait();
}
