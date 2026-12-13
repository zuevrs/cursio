//! The server that a key file names, as the system says it is now (Windows). A key file is written by the server that listens on the port that it holds, with the number of that program, and the number may be another program's
//! by the time that it is read (a number is given again once the program that had it is gone), so it is only a place to look: the program that has it is asked which file it runs and when it began, and it is the server only
//! if it is a program of Cursio's own that began before the key file was written. What is ended afterwards is that program, by the moment that it was looked at to have begun (`os_query::end_program_since`), never by the number alone.

use crate::os_query;
use std::path::Path;
use std::time::SystemTime;

/// What a key file names.
pub(super) enum Named {
    /// No program: the file says no number, or no program has it, or the program that has it is this one.
    Nobody,
    /// A program that is not the server: not one of Cursio's own, or one that began after the file was written.
    Another,
    /// The server: its number, and the moment that it began (what tells it from a program that is given the number after it).
    Server(u32, u64),
}

/// The program that `key_file` names, and what it is.
pub(super) fn named_by(key_file: &Path) -> Named {
    let Some(pid) = crate::os_socket::loopback::key_file_pid(key_file).filter(|pid| *pid != std::process::id()) else {
        return Named::Nobody;
    };
    let Some(program) = os_query::program_of(pid) else {
        return Named::Nobody;
    };
    let ours = program.file.file_name().is_some_and(|name| name.to_string_lossy().to_lowercase().starts_with("cursio"));
    let written = std::fs::metadata(key_file).and_then(|meta| meta.modified()).ok().and_then(ticks_of);
    if ours && written.is_some_and(|written| program.began <= written) {
        Named::Server(pid, program.began)
    } else {
        Named::Another
    }
}

/// A moment of the clock in the ticks of 100 nanoseconds that Windows counts from 1601 (what `FILETIME` is), which is what a program's beginning is told in.
fn ticks_of(time: SystemTime) -> Option<u64> {
    const SECONDS_FROM_1601_TO_1970: u64 = 11_644_473_600;
    let since = time.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    Some((since.as_secs() + SECONDS_FROM_1601_TO_1970) * 10_000_000 + u64::from(since.subsec_nanos() / 100))
}
