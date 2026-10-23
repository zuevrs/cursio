//! The end of the handshake (`talk_within`): what a program printed is read before its end is believed. A program that prints its
//! usage and goes is told by that line (`Reply::NotAcp`) and not as one that ended without a word, whichever of the two is noticed
//! first: that it has gone (a write to its input is refused, or the child is seen to have exited) or the line it printed (the thread
//! that reads its output may run late). These tests give the code the order of events directly, so none of them waits on how fast a
//! program starts.

use super::*;

/// A program that is already gone: nothing reads its input any more, so a write to it is refused, as it is for one that printed its
/// usage and exited before it was spoken to. Made as `talk_within` makes one (a group of its own).
fn gone() -> (std::process::Child, std::process::ChildStdin, libc::pid_t) {
    let mut command = Command::new("true");
    command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    // SAFETY: only `setsid`, which is async-signal-safe, runs between fork and exec.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = command.spawn().unwrap();
    let stdin = child.stdin.take().unwrap();
    let pid = child.id() as libc::pid_t;
    let until = Instant::now() + Duration::from_secs(60);
    while !has_exited_unreaped(pid) {
        assert!(Instant::now() < until, "`true` did not end");
        std::thread::sleep(Duration::from_millis(5));
    }
    (child, stdin, pid)
}

#[test]
fn a_program_that_printed_its_usage_and_went_before_it_was_spoken_to_is_told_by_that_line() {
    let (mut child, mut stdin, pid) = gone();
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
    let waited = wait_for_answer(&heard, 1, Instant::now() + Duration::from_secs(10), &mut printed, pid);
    assert!(matches!(waited, Wait::Closed), "its output ended");
    assert_eq!(printed, "usage: says [options]");
    reader.join().unwrap();
    drop(stdin);
    let _ = child.wait();
}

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
    assert!(started.elapsed() < Duration::from_secs(10), "{:?}: the wait for what a gone program printed has an end", started.elapsed());
    drop(stdin);
    let _ = child.wait();
}
