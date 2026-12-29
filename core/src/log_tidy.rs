//! Keeping a log that is only ever added to from growing for ever.
//!
//! The session server's own words (`server.log`: what the daemon prints, and the message of every panic) are appended at each start of the
//! daemon, and nothing ever cut them: a daemon whose thread panics every few seconds, or a machine that is left on for months, made a file
//! of hundreds of megabytes that `Report a Problem` then read the end of. At the start of a run the file is cut to its end when it is past
//! a bound, from the start of a line. It is cut in place and not replaced by a new file: a daemon that was started a moment before (two
//! windows can start one at once) holds the old file open for appending, and goes on writing to the same one.

use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::Path;

/// How large the log may be when a run begins: 1 MiB is several thousand of the lines that a daemon prints, and far more than anyone reads
/// of a log whose last lines are what a report is made from.
pub const MOST: u64 = 1 << 20;

/// How much of the end is kept when the log is cut: a quarter of the bound, so that the cut does not come again at the very next start.
pub const KEEP: u64 = 256 << 10;

/// Cuts the file at `path` to its last `keep` bytes, from the start of a line, when it is longer than `most`; whether it was cut is what
/// comes back. A file that is not there is an error to be let go, and is not made.
pub fn tidy(path: &Path, most: u64, keep: u64) -> std::io::Result<bool> {
    let mut file = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let len = file.metadata()?.len();
    if len <= most {
        return Ok(false);
    }
    let keep = keep.min(len);
    file.seek(SeekFrom::Start(len - keep))?;
    let mut tail = Vec::with_capacity(usize::try_from(keep).unwrap_or(0));
    (&mut file).take(keep).read_to_end(&mut tail)?;
    // The first line of the end was cut in the middle: what is kept begins at the next one.
    let from = tail.iter().position(|&byte| byte == b'\n').map_or(0, |at| at + 1);
    file.set_len(0)?;
    file.seek(SeekFrom::Start(0))?;
    file.write_all(&tail[from..])?;
    Ok(true)
}

#[cfg(test)]
mod tests;
