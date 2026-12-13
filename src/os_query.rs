//! What Windows says of a thread, a file, a socket and a program, asked by calls that are declared here by hand (`windows-sys` is no dependency of this crate and the lock file stays as it is). Each is the Windows side of what a Unix
//! says in one call that its `libc` has: the CPU time of a thread (`clock_gettime`), the room that a file takes (`st_blocks`), what a folder is on its disk whatever it is called (`st_dev` and `st_ino`), whether the far end of
//! a connection has gone (`recv` with `MSG_DONTWAIT`) and which program a number is. They say nothing where Windows will not, and a caller does then what it did before it could ask.
// The window asks for some of these and the session server for the rest: a build of one has the calls of the other unused.
#![cfg_attr(not(feature = "gui"), allow(dead_code, unused_imports))]

mod disk;
mod file;
mod program;
mod socket;
mod thread;

pub use disk::{bytes_on_disk, cluster_of};
pub use file::file_identity;
pub use program::{end_program_since, program_of, runs_since};
pub use socket::socket_has_hung_up;
pub use thread::thread_cpu;

type Handle = *mut std::ffi::c_void;

/// A `FILETIME`: a count of 100 nanoseconds, in two halves.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    fn ticks(self) -> u64 {
        (u64::from(self.high) << 32) | u64::from(self.low)
    }
}
