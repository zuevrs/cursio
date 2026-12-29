//! The CPU time that a thread has used.

use super::{FileTime, Handle};
use std::time::Duration;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThread() -> Handle;
    fn GetThreadTimes(thread: Handle, created: *mut FileTime, exited: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
}

/// The CPU time that the calling thread has used, in the kernel and in the program together: what a Unix calls `CLOCK_THREAD_CPUTIME_ID`. The system counts it in a tick of its scheduler (a sixty-fourth of a
/// second), so a reading of it over a second is good to a few in a hundred. None where the system does not say.
pub fn thread_cpu() -> Option<Duration> {
    let (mut created, mut exited, mut kernel, mut user) = (FileTime::default(), FileTime::default(), FileTime::default(), FileTime::default());
    // SAFETY: the handle of the calling thread is a pseudo handle that needs no closing, and the four times are memory of ours that the call fills in.
    let read = unsafe { GetThreadTimes(GetCurrentThread(), &mut created, &mut exited, &mut kernel, &mut user) };
    (read != 0).then(|| Duration::from_nanos(kernel.ticks().saturating_add(user.ticks()).saturating_mul(100)))
}
