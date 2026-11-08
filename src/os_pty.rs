//! The master end of a pane's terminal on Windows, by the names that the rest of the program uses for it, and the words of what is not there yet.
//!
//! On macOS and Linux the master of a pane is a `std::fs::File` (`pty::Spawned::master`), and everything that reads a pane, types into it,
//! resizes it or hangs it up goes through that file and its descriptor. Windows has no such file: a pseudo-console (ConPTY) is made by
//! `CreatePseudoConsole` out of two pipes and is read, written, resized and ended by calls on its own handle. That is `os_conpty`, and
//! `WinPtyHandle` (the master) and `Process` (the shell, which `server::wait_pane` waits for) are its two types under the names that
//! the other files already use. What the part of Windows that is not written yet fails with is worded here, in `not_yet`, so that no file
//! words it differently.
//!
//! On macOS and Linux outside the tests nothing of this file is compiled.

#[cfg(windows)]
pub use crate::os_conpty::{Process, WinPtyHandle};

#[cfg(any(windows, test))]
use std::io;

/// The words of a thing that is not there on Windows yet, from one place so that no file words it differently: what it was, then
/// `is not available on Windows yet`. `what` is in lower case and says what was being done (`ending a group of programs`).
#[cfg(any(windows, test))]
pub(crate) fn not_yet(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, format!("{what} is not available on Windows yet"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(error: &io::Error) -> String {
        assert_eq!(error.kind(), io::ErrorKind::Unsupported, "{error}");
        error.to_string()
    }

    #[test]
    fn the_words_are_what_was_being_done_and_that_it_is_not_there_yet_on_windows() {
        assert_eq!(said(&not_yet("ending a group of programs")), "ending a group of programs is not available on Windows yet");
        let line = not_yet("a thing").to_string();
        assert!(line.is_ascii() && !line.contains("os error") && !line.ends_with('.'), "{line}");
    }
}
