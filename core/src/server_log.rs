//! The daemon's log while the daemon runs (`b1608`).
//!
//! `server.log` is the daemon's own standard output and error: the window opens the file for appending and hands it to the daemon as both
//! (`start_daemon`), so what the daemon prints, the message of a panic, and what a child that inherited the handle says reach the file without
//! passing through any code of Cursio's. A size cannot be checked at the moment of a write, as `window_log` does for the file that it writes
//! itself. The file was cut when a run began and never after, so a daemon that stays up for months, or one whose thread panics every few
//! seconds, grew it for as long as it lived. The daemon now looks at the size every `LOOK_EVERY`, from the thread that already wakes every
//! second, and cuts the log to its end when it is past the bound that a start puts on it.
//!
//! The cut is in place (`log_tidy::tidy`) and never a new file in the old one's name: the handle that the daemon holds is open for appending to
//! that very file, and a file that was replaced would leave every later line on a name that nobody reads. What a fault prints between two looks
//! is the most that the file can hold past the bound.

use crate::log_tidy;
use std::path::Path;
use std::time::Duration;

/// How often the daemon looks at the size of its log. A look is one open and one `stat`, and a fault that prints a hundred lines of 200 bytes a second
/// writes 200 KB between two looks, a fifth of the bound.
pub(super) const LOOK_EVERY: Duration = Duration::from_secs(10);

/// Cuts the log at `path` to its end when it is past the bound that a start puts on it (`log_tidy::MOST`, kept to `log_tidy::KEEP`); whether it
/// was cut. A log that is not there, or that cannot be cut now, is let go: the look comes again.
pub(super) fn keep_within(path: &Path) -> bool {
    log_tidy::tidy(path, log_tidy::MOST, log_tidy::KEEP).unwrap_or(false)
}

/// The file that the daemon's standard output and error go to: its log, opened for appending, and made for the person alone where it is not there (what the daemon and the programs
/// that it holds print has paths of theirs and what a program said in it). A log that cannot be opened (a folder in its place, a file of somebody else's that a program
/// left when it ran once as the administrator) is a place to read what went wrong and no more: the programs of the person do not end with the window for it, and the daemon writes nowhere.
pub(super) fn open_for_the_daemon(path: &Path) -> std::io::Result<std::fs::File> {
    crate::atomic_file::append_private(path)
        .or_else(|_| std::fs::OpenOptions::new().write(true).open(if cfg!(windows) { "NUL" } else { "/dev/null" }))
}
