//! The master end of a pseudo-terminal on Windows: a stand-in, so that the files that hold a pane compile there before the real one exists.
//!
//! On macOS and Linux the master of a pane is a `std::fs::File` (`pty::Spawned::master`), and everything that reads a pane, types into it,
//! resizes it or hangs it up goes through that file and its descriptor. Windows has no such file: a pseudo-console (ConPTY) is made by
//! `CreatePseudoConsole` out of two pipes, is read and written through those pipes, and is resized and ended by calls on its own handle. The real
//! one is M4 of the Windows port and will live here. Until then `WinPtyHandle` is the shape alone: it has the `Read`, `Write` and `try_clone`
//! that the code around a pane asks of a `File`, and each of them fails with the words of `not_yet`. A pane that is started on Windows therefore
//! says why it is not there, and never waits for bytes that cannot come.
//!
//! The type exists on Windows and in the tests of every system, so that the macOS unit tests pin the words and the shape; on macOS and Linux
//! outside the tests nothing of this file is compiled.

#[cfg(any(windows, test))]
use std::io::{self, Read, Write};

/// The words of a thing that is not there on Windows yet, from one place so that no file words it differently: what it was, then
/// `is not available on Windows yet`. `what` is in lower case and says what was being done (`starting a shell on a pseudo-console`).
#[cfg(any(windows, test))]
pub(crate) fn not_yet(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, format!("{what} is not available on Windows yet"))
}

/// What `pty::Spawned::master` is on Windows. Nothing makes one yet (`pty::spawn_shell` fails before it would), so it has no constructor outside
/// this file; the real handle will hold the pseudo-console and the two pipes of it.
#[cfg(any(windows, test))]
#[derive(Debug)]
pub struct WinPtyHandle {
    _not_there_yet: (),
}

#[cfg(any(windows, test))]
impl WinPtyHandle {
    /// A second handle to the same pane, which the server gives to the thread that reads and to the one that types, as it does with a `File`.
    pub fn try_clone(&self) -> io::Result<WinPtyHandle> {
        Err(not_yet("sharing a pseudo-console between threads"))
    }
}

#[cfg(any(windows, test))]
impl Read for WinPtyHandle {
    fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
        Err(not_yet("reading from a pseudo-console"))
    }
}

#[cfg(any(windows, test))]
impl Write for WinPtyHandle {
    fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
        Err(not_yet("typing into a pseudo-console"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(not_yet("typing into a pseudo-console"))
    }
}

/// A `File` is read and written through a shared reference too (`impl Read for &File`), and the thread that reads a pane does so (`server::read_pane`):
/// the handle says the same words through one.
#[cfg(any(windows, test))]
impl Read for &WinPtyHandle {
    fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
        Err(not_yet("reading from a pseudo-console"))
    }
}

#[cfg(any(windows, test))]
impl Write for &WinPtyHandle {
    fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
        Err(not_yet("typing into a pseudo-console"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(not_yet("typing into a pseudo-console"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handle() -> WinPtyHandle {
        WinPtyHandle { _not_there_yet: () }
    }

    fn said(error: &io::Error) -> String {
        assert_eq!(error.kind(), io::ErrorKind::Unsupported, "{error}");
        error.to_string()
    }

    #[test]
    fn the_words_are_what_was_being_done_and_that_it_is_not_there_yet_on_windows() {
        assert_eq!(said(&not_yet("starting a shell on a pseudo-console")), "starting a shell on a pseudo-console is not available on Windows yet");
        let line = not_yet("a thing").to_string();
        assert!(line.is_ascii() && !line.contains("os error") && !line.ends_with('.'), "{line}");
    }

    #[test]
    fn a_handle_that_is_not_there_yet_fails_on_every_call_and_never_waits() {
        let mut handle = handle();
        let mut buffer = [0u8; 8];
        assert!(said(&handle.read(&mut buffer).unwrap_err()).ends_with("is not available on Windows yet"));
        assert!(said(&handle.write(b"ls\r").unwrap_err()).ends_with("is not available on Windows yet"));
        assert!(said(&handle.write_all(b"ls\r").unwrap_err()).ends_with("is not available on Windows yet"));
        assert!(said(&handle.flush().unwrap_err()).ends_with("is not available on Windows yet"));
        assert!(said(&handle.try_clone().unwrap_err()).ends_with("is not available on Windows yet"));
    }

    /// Only a Windows build runs this (the twins of `pty` that take the handle are not in the other builds): they do nothing, say nothing where
    /// the Unix call says nothing, and never wait.
    #[cfg(windows)]
    #[test]
    fn the_pty_calls_on_a_handle_that_is_not_there_yet_do_nothing_and_never_wait() {
        let handle = handle();
        let size = crate::pty::Size { cols: 80, rows: 24, cell_w: 8, cell_h: 16 };
        crate::pty::set_size(&handle, size);
        crate::pty::hang_up(&handle, 4242);
        crate::pty::kill(&handle, 4242);
        crate::pty::wait_for_prompt(&handle, std::time::Duration::from_secs(60));
        assert!(!crate::pty::waits_for_a_password(&handle));
        let mut buffer = [0u8; 8];
        assert!(said(&crate::pty::read_timeout(&handle, &mut buffer, 60_000).unwrap_err()).ends_with("is not available on Windows yet"));
    }
}
