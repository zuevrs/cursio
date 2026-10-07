//! Starting a shell on a pseudo-terminal.

use std::ffi::{CStr, CString};
use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

/// Descriptors made here must not leak into a program started by another
/// thread in the meantime; opening and marking them close-on-exec is done in
/// one go.
static SPAWN: Mutex<()> = Mutex::new(());

pub struct Spawned {
    pub child: Child,
    pub master: File,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
    pub cell_w: u16,
    pub cell_h: u16,
}

impl Size {
    fn winsize(self) -> libc::winsize {
        libc::winsize {
            ws_row: self.rows,
            ws_col: self.cols,
            ws_xpixel: self.cols.saturating_mul(self.cell_w),
            ws_ypixel: self.rows.saturating_mul(self.cell_h),
        }
    }
}

/// The user's shell: `$SHELL`, else the one in the password file.
fn user_shell() -> String {
    if let Some(shell) = std::env::var_os("SHELL").filter(|shell| !shell.is_empty()) {
        return shell.to_string_lossy().into_owned();
    }
    // SAFETY: getpwuid returns a pointer into static storage, or null.
    unsafe {
        let entry = libc::getpwuid(libc::getuid());
        if !entry.is_null() && !(*entry).pw_shell.is_null()
            && let Ok(shell) = CStr::from_ptr((*entry).pw_shell).to_str()
                && !shell.is_empty() {
                    return shell.to_string();
                }
    }
    if cfg!(target_os = "macos") { "/bin/zsh" } else { "/bin/sh" }.to_string()
}

/// What the shell is called: `zsh`, `fish`.
pub fn shell_name() -> String {
    user_shell().rsplit('/').next().unwrap_or("sh").to_string()
}

/// `extra` is what the shell is told about where it is: the pane, and how to
/// reach the server (see `hooks`).
pub fn spawn(cwd: Option<&Path>, size: Size, extra: &[(&str, String)]) -> io::Result<Spawned> {
    let shell = user_shell();
    let name = shell_name();

    let guard = SPAWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (mut master, mut slave) = (0, 0);
    let mut winsize = size.winsize();
    // SAFETY: the out-pointers are valid; the winsize is read, not kept.
    let status = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut winsize,
        )
    };
    if status != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: both descriptors were just opened and are owned by nobody else.
    let (master, slave) = unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
    // SAFETY: plain fcntl/tcsetattr calls on descriptors that are open.
    unsafe {
        libc::fcntl(master.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(slave.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
        // Input is UTF-8, so that erasing a character erases all of it.
        let mut modes: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(master.as_raw_fd(), &mut modes) == 0 {
            modes.c_iflag |= libc::IUTF8;
            libc::tcsetattr(master.as_raw_fd(), libc::TCSANOW, &modes);
        }
    }

    let mut command = Command::new(&shell);
    // A leading dash in argv[0] is how a shell is told to be a login shell.
    command.arg0(format!("-{name}"));
    command.stdin(Stdio::from(slave.try_clone()?));
    command.stdout(Stdio::from(slave.try_clone()?));
    command.stderr(Stdio::from(slave));

    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "Cursio");
    command.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
    command.env("SHELL", &shell);
    for (name, value) in extra {
        command.env(name, value);
    }
    if std::env::var_os("LANG").is_none() && std::env::var_os("LC_ALL").is_none() {
        // Every system has one that is UTF-8; `en_US` is not on all of them.
        command.env("LANG", if cfg!(target_os = "macos") { "en_US.UTF-8" } else { "C.UTF-8" });
    }
    // These steer this program, not the ones it starts.
    for name in [
        "CURSIO_SCRIPT",
        "CURSIO_TOPMOST",
        "CURSIO_POS",
        "CURSIO_SIZE",
        "CURSIO_THEME",
        "CURSIO_OPENED",
    ] {
        command.env_remove(name);
    }

    let cwd = cwd
        .filter(|dir| dir.is_dir())
        .and_then(|dir| CString::new(dir.as_os_str().as_bytes()).ok());
    // SAFETY: the closure only makes async-signal-safe calls, as it must
    // between fork and exec.
    unsafe {
        command.pre_exec(move || {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            // Standard input is the slave by now: make it the controlling
            // terminal of the new session.
            if libc::ioctl(0, libc::TIOCSCTTY as _, 0) == -1 {
                return Err(io::Error::last_os_error());
            }
            if let Some(dir) = &cwd {
                libc::chdir(dir.as_ptr());
            }
            unblock_signals();
            for signal in [
                libc::SIGCHLD,
                libc::SIGHUP,
                libc::SIGINT,
                libc::SIGQUIT,
                libc::SIGTERM,
                libc::SIGALRM,
                libc::SIGPIPE,
            ] {
                libc::signal(signal, libc::SIG_DFL);
            }
            Ok(())
        });
    }

    let child = command.spawn().map_err(|error| {
        io::Error::new(error.kind(), format!("cannot start {shell}: {error}"))
    })?;
    drop(guard);
    drop(command);
    Ok(Spawned {
        child,
        master: File::from(master),
    })
}

/// Lets a program that is about to start receive signals again. A child
/// inherits the signal mask of the thread that starts it, and the threads of
/// the system's pool, which the window's background work runs on, block
/// nearly every signal: a program started from one could not be asked to end.
///
/// # Safety
/// Makes only async-signal-safe calls, so it may run between fork and exec.
#[cfg(unix)]
pub unsafe fn unblock_signals() {
    // SAFETY: an empty set, and a mask for the calling thread only.
    unsafe {
        let mut set = std::mem::MaybeUninit::<libc::sigset_t>::uninit();
        libc::sigemptyset(set.as_mut_ptr());
        libc::pthread_sigmask(libc::SIG_SETMASK, set.as_ptr(), std::ptr::null_mut());
    }
}

pub fn set_size(master: &File, size: Size) {
    let winsize = size.winsize();
    // SAFETY: the descriptor is open for as long as the file is.
    unsafe {
        libc::ioctl(master.as_raw_fd(), libc::TIOCSWINSZ as _, &winsize);
    }
}

/// Sends a hang-up to the session, as closing a terminal window does: to the
/// shell and to whatever has the terminal in the foreground.
pub fn hang_up(master: &File, shell_pid: u32) {
    // SAFETY: signalling process groups; a group that is gone is an error we
    // ignore.
    unsafe {
        let foreground = libc::tcgetpgrp(master.as_raw_fd());
        for group in [foreground, shell_pid as libc::pid_t] {
            if group > 1 {
                libc::killpg(group, libc::SIGHUP);
                libc::killpg(group, libc::SIGCONT);
            }
        }
    }
}

/// The last resort.
pub fn kill(master: &File, shell_pid: u32) {
    // SAFETY: as above.
    unsafe {
        let foreground = libc::tcgetpgrp(master.as_raw_fd());
        for group in [foreground, shell_pid as libc::pid_t] {
            if group > 1 {
                libc::killpg(group, libc::SIGKILL);
            }
        }
    }
}

/// Reads whatever is there, giving up after `timeout_ms` if there is nothing.
/// Returns `Ok(None)` on a timeout.
/// Waits until the program on the pty has taken over the terminal, for at
/// most `limit`. A shell that is ready for a command turns the terminal's
/// echo off so that it can edit the line itself; until then, anything typed
/// is echoed raw by the terminal driver and then drawn again by the shell.
pub fn wait_for_prompt(master: &File, limit: std::time::Duration) {
    let started = std::time::Instant::now();
    while started.elapsed() < limit {
        // SAFETY: reads the settings of a descriptor we keep open into a
        // value we own; a failure just ends the wait.
        let ready = unsafe {
            let mut settings: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(master.as_raw_fd(), &mut settings) != 0 {
                return;
            }
            settings.c_lflag & libc::ECHO == 0
        };
        if ready {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
}

pub fn read_timeout(file: &File, buffer: &mut [u8], timeout_ms: i32) -> io::Result<Option<usize>> {
    use std::io::Read as _;
    let mut poll = libc::pollfd {
        fd: file.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid pollfd.
    let ready = unsafe { libc::poll(&mut poll, 1, timeout_ms) };
    if ready < 0 {
        let error = io::Error::last_os_error();
        return if error.kind() == io::ErrorKind::Interrupted {
            Ok(None)
        } else {
            Err(error)
        };
    }
    if ready == 0 {
        return Ok(None);
    }
    // (A POLLNVAL answer means poll does not understand this device; reading
    // is then the only way to find out.)
    let mut file = file;
    match file.read(buffer) {
        Ok(read) => Ok(Some(read)),
        Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(None),
        Err(error) => Err(error),
    }
}

/// The exit code of a finished child: its own, or 128 plus the signal.
pub fn exit_code(status: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt as _;
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;
    use std::os::unix::process::ExitStatusExt as _;

    /// A program that is started from a thread that blocks the signal asked
    /// to end, and asks itself to end: how it fares, and what it said.
    fn ask_to_end(unblock: bool) -> (Option<i32>, String) {
        std::thread::spawn(move || {
            // SAFETY: a mask for this thread only.
            unsafe {
                let mut set = std::mem::MaybeUninit::<libc::sigset_t>::uninit();
                libc::sigemptyset(set.as_mut_ptr());
                libc::sigaddset(set.as_mut_ptr(), libc::SIGTERM);
                libc::pthread_sigmask(libc::SIG_BLOCK, set.as_ptr(), std::ptr::null_mut());
            }
            let mut command = Command::new("/bin/sh");
            command
                .args(["-c", "kill -TERM $$; sleep 0.3; echo survived"])
                .stdout(Stdio::piped());
            if unblock {
                // SAFETY: only async-signal-safe calls between fork and exec.
                unsafe {
                    command.pre_exec(|| {
                        unblock_signals();
                        Ok(())
                    });
                }
            }
            let mut child = command.spawn().unwrap();
            let mut said = String::new();
            child.stdout.take().unwrap().read_to_string(&mut said).unwrap();
            (child.wait().unwrap().signal(), said)
        })
        .join()
        .unwrap()
    }

    #[test]
    fn a_program_started_after_unblocking_signals_can_be_asked_to_end() {
        let (signal, said) = ask_to_end(true);
        assert_eq!(signal, Some(libc::SIGTERM));
        assert_eq!(said.trim(), "");
    }
}
