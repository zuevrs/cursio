//! The end of a session server that was asked to end and did not (`Session::shutdown_and_wait`).
//!
//! A person pressed `End all panes and restart server` on a server of a build from before the turn in place, and it did not end: it was asked over the window's own conversation and again over a connection of its
//! own, and it went on, so the next window met it again. The press now ends it for sure. The program that listens at the server's socket is found by asking the system who it is (never by the number that the
//! welcome said when the window met the server, which may be another program's by now), it must be a program of Cursio's own, and it is told to end and, a little later, killed. This is the person's own word, `End all
//! panes`, carried out to its end; nothing else calls it, and a turn of the server into a new build never does (it ends no pane).

use std::path::Path;
use std::time::Duration;

/// How long after the first ask a server that is still there is told to end by a signal.
pub(super) const TERMINATE_AFTER: Duration = Duration::from_secs(4);

/// How long after the first ask a server that is still there is killed.
pub(super) const KILL_AFTER: Duration = Duration::from_secs(7);

/// What has been done to the server so far, and which process it is.
#[derive(Default)]
pub(super) struct Ending {
    pid: Option<u32>,
    terminated: bool,
    killed: bool,
}

impl Ending {
    /// What is to be done `waited` after the ask: the server is told to end by a signal, then killed, and when its process is gone and its socket is not, the socket is taken away (a server that is killed cannot).
    pub(super) fn step(&mut self, key_file: &Path, waited: Duration) {
        #[cfg(unix)]
        {
            if !self.terminated && waited >= TERMINATE_AFTER {
                self.terminated = true;
                self.pid = unix::listener_at(key_file).filter(|&pid| unix::is_cursio_to_end(pid));
                if let Some(pid) = self.pid {
                    log::warn!("the session server did not end when it was asked: it is told to end by a signal");
                    unix::signal(pid, libc::SIGTERM);
                }
            }
            if !self.killed && waited >= KILL_AFTER {
                self.killed = true;
                // The same process, when it still is the one that listens: a process that was found is the only one that is killed.
                if let Some(pid) = self.pid.filter(|&pid| !unix::is_gone(pid)) {
                    log::warn!("the session server did not end when it was told to: it is killed");
                    unix::signal(pid, libc::SIGKILL);
                }
            }
            if let Some(pid) = self.pid
                && (self.terminated || self.killed)
                && unix::is_gone(pid)
            {
                let _ = std::fs::remove_file(key_file);
            }
        }
        #[cfg(not(unix))]
        {
            let _ = (key_file, waited, &self.pid, self.terminated, self.killed);
        }
    }
}

#[cfg(unix)]
mod unix {
    use std::os::fd::AsRawFd as _;
    use std::os::unix::net::UnixStream;
    use std::path::{Path, PathBuf};

    /// The process number of the program that listens at the socket `key_file`, as the system says it, and none where nothing listens or the system does not say. A connection to a socket that is not answered is
    /// still made (it waits in the queue), and the system names the program that listens on it all the same.
    #[cfg(target_os = "macos")]
    pub(super) fn listener_at(key_file: &Path) -> Option<u32> {
        // The level and the option of the system's own header (`sys/un.h`): LOCAL_PEERPID of SOL_LOCAL.
        const SOL_LOCAL: libc::c_int = 0;
        const LOCAL_PEERPID: libc::c_int = 2;
        let stream = UnixStream::connect(key_file).ok()?;
        let mut pid: libc::c_int = 0;
        let mut len = size_of::<libc::c_int>() as libc::socklen_t;
        // SAFETY: `stream` is a connected socket that lives through the call, and `pid` and `len` are the room for the option that is read into them.
        let said = unsafe { libc::getsockopt(stream.as_raw_fd(), SOL_LOCAL, LOCAL_PEERPID, (&raw mut pid).cast(), &raw mut len) };
        (said == 0 && pid > 0).then_some(pid as u32)
    }

    /// The same where the system keeps the credentials of the other end of a socket (`SO_PEERCRED`).
    #[cfg(not(target_os = "macos"))]
    pub(super) fn listener_at(key_file: &Path) -> Option<u32> {
        let stream = UnixStream::connect(key_file).ok()?;
        let mut cred = libc::ucred { pid: 0, uid: 0, gid: 0 };
        let mut len = size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: as above, with the room for the credentials.
        let said = unsafe { libc::getsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut cred).cast(), &raw mut len) };
        (said == 0 && cred.pid > 0).then_some(cred.pid as u32)
    }

    /// The file of the program that runs as `pid`, where the system says it.
    #[cfg(target_os = "macos")]
    fn program_of(pid: u32) -> Option<PathBuf> {
        use std::os::unix::ffi::OsStringExt as _;
        // What the system's own header calls PROC_PIDPATHINFO_MAXSIZE.
        let mut buffer = vec![0u8; 4096];
        // SAFETY: `buffer` is as long as the length that is said.
        let length = unsafe { libc::proc_pidpath(pid as libc::c_int, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
        if length <= 0 {
            return None;
        }
        buffer.truncate(length as usize);
        Some(PathBuf::from(std::ffi::OsString::from_vec(buffer)))
    }

    #[cfg(not(target_os = "macos"))]
    fn program_of(pid: u32) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{pid}/exe")).ok()
    }

    /// Whether `pid` is a program of Cursio's own and not this process: the only kind that a press of `End all panes` ends by a signal.
    pub(super) fn is_cursio_to_end(pid: u32) -> bool {
        pid != std::process::id() && program_of(pid).and_then(|path| path.file_name().map(|name| name.to_string_lossy().starts_with("cursio"))).unwrap_or(false)
    }

    /// Whether the process `pid` has ended. A program that this process started and that ended is taken from the system first, as a child that nobody waits for stays on its list for ever.
    pub(super) fn is_gone(pid: u32) -> bool {
        // SAFETY: `waitpid` with no status asked for reaps the child `pid` when it has ended and does nothing for a process that is not this one's child.
        let reaped = unsafe { libc::waitpid(pid as libc::pid_t, std::ptr::null_mut(), libc::WNOHANG) };
        if reaped == pid as libc::pid_t {
            return true;
        }
        // SAFETY: signal 0 asks only whether the process is there.
        let there = unsafe { libc::kill(pid as libc::pid_t, 0) } == 0;
        !there && std::io::Error::last_os_error().raw_os_error() != Some(libc::EPERM)
    }

    /// Sends `signal` to `pid`.
    pub(super) fn signal(pid: u32, signal: libc::c_int) {
        // SAFETY: `pid` is a process that the caller found to be the server that listens at the socket and a program of Cursio's own.
        unsafe {
            libc::kill(pid as libc::pid_t, signal);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// The program that the system names for a process is the file that it runs.
        #[test]
        fn the_system_names_the_program_of_a_process() {
            let own = program_of(std::process::id()).expect("this process has a program");
            assert!(own.is_file(), "{}", own.display());
        }

        /// This process is never one to end: a window that talks to a server of its own process (a test, a window with its server inside) would end itself.
        #[test]
        fn this_process_is_not_one_to_end() {
            assert!(!is_cursio_to_end(std::process::id()));
        }

        /// A program that is not Cursio's own is not ended by a press of `End all panes`, whatever number is asked of.
        #[test]
        fn a_program_that_is_not_cursios_is_not_to_end() {
            let mut child = crate::testkit::quiet_child::quiet_child();
            let pid = child.id();
            assert!(!is_cursio_to_end(pid));
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
