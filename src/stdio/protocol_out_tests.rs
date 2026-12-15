//! The copy of standard output that `--stdio` and `--far` answer on (`protocol_out`) is not held by a program that they start. A `dup` of a descriptor is no close-on-exec copy, and a program
//! that git leaves behind (a daemon that it starts for a repository that asks for one) would hold the pipe that the window reads for as long as it lives.

use super::*;
use std::os::fd::AsRawFd as _;
use std::process::Command;

/// Whether a program that this one starts holds the descriptor with the number `number`.
fn held_by_a_started_program(number: i32) -> bool {
    Command::new("/bin/sh").args(["-c", &format!("[ -e /dev/fd/{number} ]")]).status().is_ok_and(|status| status.success())
}

#[test]
fn a_program_that_is_started_does_not_hold_the_copy_that_the_far_end_answers_on() {
    let out = protocol_out().expect("a copy of standard output");
    // The control, which says that the way of looking sees what it looks for: a copy that `dup` makes is held by a program that is started.
    // SAFETY: a copy of descriptor 1, which is open, that this test closes again.
    let plain = unsafe { libc::dup(1) };
    assert!(plain >= 0, "a copy is made");
    let control = held_by_a_started_program(plain);
    // SAFETY: the copy that was made above and is ours.
    unsafe { libc::close(plain) };
    assert!(control, "the control: a program that is started holds a copy that `dup` made");
    assert!(!held_by_a_started_program(out.as_raw_fd()), "a program that is started holds the copy that the far end answers on");
}
