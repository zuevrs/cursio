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

/// Whether what the environment says under this name is about whatever started
/// Cursio (or its server), and not about the panes.
///
/// * `NO_COLOR` and `FORCE_COLOR` are put there by the tools that run commands
///   for a program (an editor's agent, a CI job) so that what comes back is
///   plain. A server started by one of them would make every program in every
///   pane plain for as long as it lives: no colour, and nothing to see which
///   line is chosen in a menu. Someone who wants it plain says so in the files
///   a login shell reads, which are read again in the pane.
/// * The size of a screen that is not this one, and the name of the terminal,
///   multiplexer or editor that started it, are not true here.
fn belongs_to_the_starter(name: &str) -> bool {
    const NAMES: &[&str] = &[
        "NO_COLOR",
        "FORCE_COLOR",
        "CLICOLOR_FORCE",
        "COLORFGBG",
        "COLUMNS",
        "LINES",
        "TERM_SESSION_ID",
        "LC_TERMINAL",
        "LC_TERMINAL_VERSION",
        "TMUX",
        "TMUX_PANE",
        "STY",
        "VTE_VERSION",
        "WT_SESSION",
        "WT_PROFILE_ID",
        "KONSOLE_VERSION",
        "SSH_CONNECTION",
        "SSH_CLIENT",
        "SSH_TTY",
        // The app that started it; the shell is told it is Cursio instead.
        "__CFBundleIdentifier",
        // The key of the chat pane that a Cursio was started from: it is not the key of any pane here, and a pane
        // that is not started to run a chat has none (see `chat::Token`).
        crate::chat::PANE_VARIABLE,
    ];
    const PREFIXES: &[&str] = &["ITERM_", "KITTY_", "WEZTERM_", "GHOSTTY_", "ALACRITTY_", "WARP_", "VSCODE_", "CURSOR_"];
    NAMES.contains(&name) || PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

/// Takes out of what a program is started with, of the variables named, those
/// that are about whatever started Cursio.
fn forget_the_starter(command: &mut Command, names: impl IntoIterator<Item = std::ffi::OsString>) {
    for name in names {
        if name.to_str().is_some_and(belongs_to_the_starter) {
            command.env_remove(&name);
        }
    }
}

/// `extra` is what the shell is told about where it is: the pane, and how to
/// reach the server (see `hooks`). `history_at_once` is whether zsh is asked to
/// write each command to its history file as it is run.
pub fn spawn(
    cwd: Option<&Path>,
    size: Size,
    extra: &[(&str, String)],
    history_at_once: bool,
    shell_integration: bool,
) -> io::Result<Spawned> {
    let shell = user_shell();
    let plan = crate::shellint::prepare(&shell, shell_integration);
    spawn_shell(&shell, cwd, size, extra, history_at_once, &plan)
}

/// The same for a shell that is named, started as `plan` says (see `shellint`): what a test needs, which must not change
/// `$SHELL` of the whole program to get it.
pub fn spawn_shell(
    shell: &str,
    cwd: Option<&Path>,
    size: Size,
    extra: &[(&str, String)],
    history_at_once: bool,
    plan: &crate::shellint::Plan,
) -> io::Result<Spawned> {
    let name = shell.rsplit('/').next().unwrap_or("sh").trim_start_matches('-').to_string();

    let guard = SPAWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (mut master, mut slave) = (0, 0);
    let mut winsize = size.winsize();
    // SAFETY: the out-pointers are valid; the winsize is read, not kept. It is
    // given as a pointer because the two systems declare it differently (macOS
    // takes a mutable one, Linux a constant one), and a reference is right for
    // only one of them.
    let status = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::addr_of_mut!(winsize),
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

    let mut command = Command::new(shell);
    // A leading dash in argv[0] is how a shell is told to be a login shell.
    command.arg0(if plan.not_login { name.clone() } else { format!("-{name}") });
    if name == "zsh" && history_at_once {
        // zsh writes its history when a shell ends, unless told otherwise: the
        // commands of a shell that lives for days (as these do) would never be
        // there to be found. This is the one thing the user's own files can
        // still change, and the settings can say not to.
        command.args(["-o", "inc_append_history"]);
    }
    command.args(&plan.args);
    command.stdin(Stdio::from(slave.try_clone()?));
    command.stdout(Stdio::from(slave.try_clone()?));
    command.stderr(Stdio::from(slave));

    forget_the_starter(&mut command, std::env::vars_os().map(|(name, _)| name));
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "Cursio");
    if cfg!(target_os = "macos") {
        // What Terminal and iTerm say too: which app the shell is in.
        command.env("__CFBundleIdentifier", "dev.cursio.terminal");
    }
    command.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
    command.env("SHELL", shell);
    for (name, value) in extra {
        command.env(name, value);
    }
    // What makes the shell say its marks goes last: the person's own variables of the same names were handed on by `plan`.
    for (name, value) in &plan.env {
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
        io::Error::new(error.kind(), format!("cannot start {shell}: {}", crate::io_words::why(&error)))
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
    fn what_a_starter_says_about_itself_is_told_apart_from_what_a_person_sets() {
        for name in [
            "NO_COLOR",
            "FORCE_COLOR",
            "COLUMNS",
            "LINES",
            "TMUX",
            "TERM_SESSION_ID",
            "ITERM_SESSION_ID",
            "KITTY_WINDOW_ID",
            "VSCODE_PID",
            "CURSOR_AGENT",
            "__CFBundleIdentifier",
            "CURSIO_CHAT",
        ] {
            assert!(belongs_to_the_starter(name), "{name}");
        }
        for name in ["PATH", "HOME", "LANG", "SSH_AUTH_SOCK", "CLICOLOR", "XCURSOR_SIZE", "EDITOR", "CURSIO_HOME", "OLLAMA_API_KEY"] {
            assert!(!belongs_to_the_starter(name), "{name}");
        }
    }

    #[test]
    fn a_pane_is_not_made_plain_by_the_tool_that_started_cursio() {
        let mut command = Command::new("/usr/bin/env");
        command
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", "/home/me")
            .env("NO_COLOR", "1")
            .env("FORCE_COLOR", "0")
            .env("VSCODE_PID", "42");
        let names = ["PATH", "HOME", "NO_COLOR", "FORCE_COLOR", "VSCODE_PID"].map(std::ffi::OsString::from);
        forget_the_starter(&mut command, names);
        let said = String::from_utf8(command.output().unwrap().stdout).unwrap();
        let lines: Vec<&str> = said.lines().collect();
        assert!(lines.contains(&"HOME=/home/me"), "{lines:?}");
        assert!(lines.contains(&"PATH=/usr/bin:/bin"), "{lines:?}");
        assert!(!said.contains("NO_COLOR") && !said.contains("FORCE_COLOR") && !said.contains("VSCODE"), "{said}");
    }

    #[test]
    fn a_program_started_after_unblocking_signals_can_be_asked_to_end() {
        let (signal, said) = ask_to_end(true);
        assert_eq!(signal, Some(libc::SIGTERM));
        assert_eq!(said.trim(), "");
    }
}
