//! A program that is started and then nobody asks after is waited for when it ends, and does not stay in the system's list as a dead entry until this program ends.
//!
//! A `Child` that is only dropped is not waited for, and the program that it was stays a dead entry (a zombie) for as long as the program that started it lives: one for each time a
//! person opens a file with the system's `open`, and one for every other program that is started to do one thing. `leave_to_itself` gives it a thread that waits. The scan says that no
//! program of Cursio's own is started and dropped as it was.

use super::*;
use std::process::Stdio;
use std::time::{Duration, Instant};

/// Waits until `so`, for `limit` (more on a slow machine), and says whether it was.
fn until(limit: Duration, mut so: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + crate::testkit::slack_for(limit);
    loop {
        if so() {
            return true;
        }
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_program_that_is_left_to_itself_is_waited_for_when_it_ends_and_one_that_is_dropped_is_not() {
    let dropped = Command::new("/usr/bin/true").stdin(Stdio::null()).spawn().expect("a program starts");
    let dropped_number = dropped.id() as Pid;
    drop(dropped);
    let left = Command::new("/usr/bin/true").stdin(Stdio::null()).spawn().expect("a program starts");
    let left_number = left.id() as Pid;
    leave_to_itself(left);
    assert!(until(Duration::from_secs(5), || !exists(left_number)), "the program that was left to itself is gone from the list when it has ended");
    // The control, which says that the way of looking sees what it looks for: the one that was dropped ended as quickly and is still there, as a dead entry.
    assert!(crate::procinfo::is_zombie(dropped_number), "the control: a program that is only dropped stays in the list as a dead entry");
    // What the control left is taken, so that the test leaves nothing behind.
    let mut status = 0;
    // SAFETY: waits for a child of this program that its own `Child` was dropped without waiting for.
    unsafe { libc::waitpid(dropped_number, &mut status, 0) };
}

#[test]
fn a_program_that_is_left_to_itself_is_not_ended_and_goes_on_to_the_end_of_its_own_work() {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "sleep 0.3"]).stdin(Stdio::null());
    let child = command.spawn().expect("a program starts");
    let number = child.id() as Pid;
    leave_to_itself(child);
    assert!(exists(number), "it runs when it is left to itself");
    assert!(until(Duration::from_secs(10), || !exists(number)), "it ends by its own end and is waited for then");
}
