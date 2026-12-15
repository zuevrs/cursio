//! Starting a shell on a pseudo-terminal.

#[cfg(unix)]
use std::ffi::CString;
#[cfg(unix)]
use std::fs::File;
use std::io;
#[cfg(unix)]
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt as _;
#[cfg(unix)]
use std::os::unix::process::CommandExt as _;
use std::path::Path;
// `Stdio` is for the Unix start, which gives the shell the pseudo-terminal as its three standard streams.
#[cfg_attr(windows, allow(unused_imports))]
use std::process::{Child, Command, Stdio};
#[cfg(unix)]
use std::sync::Mutex;

#[cfg(windows)]
use crate::os_pty::WinPtyHandle;

/// Descriptors made here must not leak into a program started by another
/// thread in the meantime; opening and marking them close-on-exec is done in
/// one go.
#[cfg(unix)]
static SPAWN: Mutex<()> = Mutex::new(());

#[cfg(unix)]
pub struct Spawned {
    pub child: Child,
    pub master: File,
}

/// The shell that was started, and the master end of its pseudo-console: on Windows the shell is `os_pty::Process` and the console is
/// `os_pty::WinPtyHandle`, both made by `os_conpty::spawn`.
#[cfg(windows)]
pub struct Spawned {
    pub child: Process,
    pub master: WinPtyHandle,
}

/// What waits for the shell of a pane to end (`server::wait_pane`): the `Child` of a Unix, and on Windows `os_pty::Process`, which has the
/// calls that are made of one (`id`, `wait`, `try_wait`, `kill`).
#[cfg(unix)]
pub type Process = Child;
#[cfg(windows)]
pub type Process = crate::os_pty::Process;

/// The master end of a pane's terminal, by the name that a place that holds one gives it: the `File` of a Unix, and on Windows `os_pty::WinPtyHandle`,
/// which is what `Spawned::master` is there. The code that reads a pane, types into it and hangs it up names this and not the type.
#[cfg(unix)]
pub type Master = File;
#[cfg(windows)]
pub type Master = WinPtyHandle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
    pub cell_w: u16,
    pub cell_h: u16,
}

#[cfg(unix)]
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

/// The user's shell: `$SHELL`, else the one in the password file, each where a program is there to start (`os_shell::default_shell`, which is the one place that says it). The server
/// reads it too (`os_shell::start_line`: a prompt is spelt for the shell of the pane), as it does on Windows.
#[cfg(unix)]
pub(crate) fn user_shell() -> String {
    crate::os_shell::default_shell().to_string_lossy().into_owned()
}

/// The user's shell on Windows: `SHELL` where something set it (Git Bash and MSYS do) and names a program that can be started, else the first of PowerShell 7 (`pwsh`, where the PATH has it),
/// Windows PowerShell and `cmd` that is there (`os_shell::default_shell`).
#[cfg(windows)]
pub(crate) fn user_shell() -> String {
    crate::os_shell::pane_shell(shell_set(), crate::os_shell::default_shell).to_string_lossy().into_owned()
}

/// What `SHELL` says on Windows, where something set it (Git Bash and MSYS do) and a program is there for it (`os_shell::shell_is_there`: a Git for Windows that was taken away, or the `/usr/bin/bash` of an MSYS
/// shell, would give every pane that dies at once): the shell of a pane before any is looked for. The list of shells reads it here (`os_shell::list::installed`) and works out the rest from the files it asks
/// about, so that it walks no folder of the PATH.
#[cfg(windows)]
pub(crate) fn shell_set() -> Option<std::ffi::OsString> {
    std::env::var_os("SHELL").filter(|shell| crate::os_shell::shell_is_there(std::path::Path::new(shell)))
}

/// What the shell is called: `zsh`, `fish`.
#[cfg(unix)]
pub fn shell_name() -> String {
    user_shell().rsplit('/').next().unwrap_or("sh").to_string()
}

/// What the shell is called on Windows: `cmd`, `pwsh`, `bash`.
#[cfg(windows)]
pub fn shell_name() -> String {
    shell_file_name(&user_shell())
}

/// The name of a shell from its path, written with `/` or `\`: the folders and a `.exe` after the name are not part of it (`C:\Windows\System32\cmd.exe`
/// is `cmd`). It is not in the Unix build, where the path is split on `/` alone, but the tests of every system pin it.
#[cfg(any(windows, test))]
fn shell_file_name(path: &str) -> String {
    let file = path.rsplit(['/', '\\']).next().unwrap_or("cmd");
    let stem = match file.len().checked_sub(4) {
        Some(at) if file.is_char_boundary(at) && file[at..].eq_ignore_ascii_case(".exe") => &file[..at],
        _ => file,
    };
    if stem.is_empty() { "cmd" } else { stem }.to_string()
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
/// * What an agent reads for itself is not about the starter, whatever its name begins with (`an_agent_reads`): the prefix `CURSOR_` is the Cursor
///   IDE's (`CURSOR_TRACE_ID`, `CURSOR_AGENT`), and also the folder where Cursor Agent keeps its login and its sessions.
/// * What a session of an agent leaves for the programs it runs (a card's `outer_session_env`: Claude Code's `CLAUDECODE` and its session ids) says
///   "this runs inside that session": a Claude Code started in a pane of a server that was started from one would take itself for a nested session
///   (b856). They are taken out by their whole names, and never a folder that an agent reads for itself.
fn belongs_to_the_starter(name: &str) -> bool {
    if an_agent_reads(name) {
        return false;
    }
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
    NAMES.contains(&name)
        || PREFIXES.iter().any(|prefix| name.starts_with(prefix))
        || crate::vendors::outer_session::is_left_by_an_outer_session(name)
}

/// Whether a variable is one that an agent reads for itself: the folder that a card says it keeps its files in (`config_env_vars` of every card:
/// `CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `CURSOR_CONFIG_DIR` ...), and what Cursor Agent names for itself: its key and its endpoint (`cursor-agent --help`:
/// `CURSOR_API_KEY`, `CURSOR_API_ENDPOINT`) and the folder that it keeps its data in (`CURSOR_DATA_DIR`). The window reads the same folder (`cursor_store::base`),
/// so a pane that did not see it had an agent that looked in `~/.cursor` while the window looked in the folder that the person named (`fix179`, b698).
/// Every other name that begins with `CURSOR_` stays the IDE's: it says what the IDE or a hook of Cursor Agent knows of ITS session.
fn an_agent_reads(name: &str) -> bool {
    const CURSOR_AGENT_READS: &[&str] = &["CURSOR_API_KEY", "CURSOR_API_ENDPOINT", "CURSOR_DATA_DIR"];
    CURSOR_AGENT_READS.contains(&name) || crate::vendors::all().iter().any(|vendor| vendor.spec().config_env_vars.contains(&name))
}

/// Takes out of what a program is started with, of the variables named, those
/// that are about whatever started Cursio.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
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

/// A program in place of the login shell (`terminal_command`, build104 t5): `words` are the program, as a path from the root, and its arguments,
/// started as they are, with the environment that a shell is given and no shell to read them. It is not a login shell (its name has no leading dash,
/// as for a program that a shell starts) and no start-up scripts are put in front of it. `SHELL` is still the person's shell, for the programs that
/// start one.
pub fn spawn_program(words: &[String], cwd: Option<&Path>, size: Size, extra: &[(&str, String)]) -> io::Result<Spawned> {
    let Some((program, arguments)) = words.split_first() else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "no program to start"));
    };
    let plan = crate::shellint::Plan { args: arguments.to_vec(), not_login: true, ..crate::shellint::Plan::default() };
    let mut extra = extra.to_vec();
    extra.push(("SHELL", user_shell()));
    spawn_shell(program, cwd, size, &extra, false, &plan)
}

/// The folder that a program is started in, as the child is told of it: none where there is none or it is no folder (the program then starts where the server is). It asks the disk, which
/// may not answer, so it is asked before `SPAWN` is taken and never with it held: every other start of a pane in every window waits for that lock.
#[cfg(unix)]
fn folder_to_start_in(cwd: Option<&Path>) -> Option<CString> {
    cwd.filter(|dir| dir.is_dir()).and_then(|dir| CString::new(dir.as_os_str().as_bytes()).ok())
}

/// Opens the two ends of a pseudo-terminal, close-on-exec from the moment that they exist, with the size of the window that is asked. `openpty` makes them as they are and what
/// marks them comes after the whole of its work, a window in which a program that another thread starts (git, ssh, a probe) holds both for as long as it lives: a copy of the
/// master end keeps a pane from being hung up when it is closed. Called with the lock of the starts of panes held, as `ptsname` keeps its answer in a place of its own.
#[cfg(unix)]
fn open_pair(size: Size) -> io::Result<(OwnedFd, OwnedFd)> {
    // SAFETY: plain calls on descriptors that this function has just opened and owns; the name that `ptsname` gives is copied at once.
    unsafe {
        let master = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC);
        if master < 0 {
            return Err(io::Error::last_os_error());
        }
        let master = OwnedFd::from_raw_fd(master);
        if libc::grantpt(master.as_raw_fd()) != 0 || libc::unlockpt(master.as_raw_fd()) != 0 {
            return Err(io::Error::last_os_error());
        }
        let name = libc::ptsname(master.as_raw_fd());
        if name.is_null() {
            return Err(io::Error::last_os_error());
        }
        let name = std::ffi::CStr::from_ptr(name).to_owned();
        let slave = libc::open(name.as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC);
        if slave < 0 {
            return Err(io::Error::last_os_error());
        }
        let slave = OwnedFd::from_raw_fd(slave);
        let winsize = size.winsize();
        libc::ioctl(master.as_raw_fd(), libc::TIOCSWINSZ as _, &winsize);
        Ok((master, slave))
    }
}

/// The same for a shell that is named, started as `plan` says (see `shellint`): what a test needs, which must not change
/// `$SHELL` of the whole program to get it.
#[cfg(unix)]
pub fn spawn_shell(
    shell: &str,
    cwd: Option<&Path>,
    size: Size,
    extra: &[(&str, String)],
    history_at_once: bool,
    plan: &crate::shellint::Plan,
) -> io::Result<Spawned> {
    let name = shell.rsplit('/').next().unwrap_or("sh").trim_start_matches('-').to_string();
    let cwd = folder_to_start_in(cwd);

    let guard = SPAWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (master, slave) = open_pair(size)?;
    // SAFETY: plain tcgetattr/tcsetattr calls on a descriptor that is open.
    unsafe {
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
        io::Error::new(error.kind(), format!("cannot start {shell}: {}", crate::io_words::why_not_started(&error)))
    })?;
    drop(guard);
    drop(command);
    Ok(Spawned {
        child,
        master: File::from(master),
    })
}

/// What a program in a pane is started with on Windows, as the list of names and values that `CreateProcessW` takes: what this program has, less
/// what is about whatever started it (`belongs_to_the_starter`), then what a pane is told, as the Unix start does it on a `Command`. A name is read
/// without regard to case there, so a name that is set again replaces the old one whatever its case, and the names of the starter are matched
/// in upper case. `SHELL` is not made up (the Unix start sets it to the shell): programs on Windows that find it take it for a Unix shell, and
/// `extra` still sets it where the caller means it. It is not in the Unix build, but the tests of every system pin it.
#[cfg(any(windows, test))]
fn pane_environment(
    inherited: impl IntoIterator<Item = (std::ffi::OsString, std::ffi::OsString)>,
    extra: &[(&str, String)],
    plan: &crate::shellint::Plan,
) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    use std::ffi::OsString;
    fn forget(variables: &mut Vec<(OsString, OsString)>, name: &str) {
        variables.retain(|(have, _)| !have.to_string_lossy().eq_ignore_ascii_case(name));
    }
    fn put(variables: &mut Vec<(OsString, OsString)>, name: &str, value: &str) {
        forget(variables, name);
        variables.push((OsString::from(name), OsString::from(value)));
    }
    let mut variables: Vec<(OsString, OsString)> = inherited
        .into_iter()
        .filter(|(name, _)| !name.to_str().is_some_and(|name| belongs_to_the_starter(&name.to_ascii_uppercase())))
        .collect();
    put(&mut variables, "TERM", "xterm-256color");
    put(&mut variables, "COLORTERM", "truecolor");
    put(&mut variables, "TERM_PROGRAM", "Cursio");
    put(&mut variables, "TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
    for (name, value) in extra {
        put(&mut variables, name, value);
    }
    // What makes the shell say its marks goes last, as on Unix: the person's own variables of the same names were handed on by `plan`.
    for (name, value) in &plan.env {
        put(&mut variables, name, value);
    }
    // These steer this program, not the ones it starts.
    for name in ["CURSIO_SCRIPT", "CURSIO_TOPMOST", "CURSIO_POS", "CURSIO_SIZE", "CURSIO_THEME", "CURSIO_OPENED"] {
        forget(&mut variables, name);
    }
    variables
}

/// A shell on a pseudo-console (`os_conpty`): the program is started with the environment of a pane (`pane_environment`), in `cwd` if that is a
/// folder, on a console of the size of the pane. The words of a start that failed are the Unix ones.
#[cfg(windows)]
pub fn spawn_shell(
    shell: &str,
    cwd: Option<&Path>,
    size: Size,
    extra: &[(&str, String)],
    history_at_once: bool,
    plan: &crate::shellint::Plan,
) -> io::Result<Spawned> {
    let mut arguments = Vec::new();
    if shell_file_name(shell) == "zsh" && history_at_once {
        arguments.extend(["-o".to_string(), "inc_append_history".to_string()]);
    }
    arguments.extend(plan.args.iter().cloned());
    let environment = pane_environment(std::env::vars_os(), extra, plan);
    let (child, master) = crate::os_conpty::spawn(shell, &arguments, cwd.filter(|dir| dir.is_dir()), &environment, size.cols, size.rows)
        .map_err(|error| io::Error::new(error.kind(), format!("cannot start {shell}: {}", crate::io_words::why(&error))))?;
    Ok(Spawned { child, master })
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

#[cfg(unix)]
pub fn set_size(master: &File, size: Size) {
    let winsize = size.winsize();
    // SAFETY: the descriptor is open for as long as the file is.
    unsafe {
        libc::ioctl(master.as_raw_fd(), libc::TIOCSWINSZ as _, &winsize);
    }
}

/// A pseudo-console is resized by `ResizePseudoConsole` on its handle, which tells the program on it. A console that is gone (the program has
/// ended) refuses, as the `ioctl` of a closed terminal does, and the call has no way to say so.
#[cfg(windows)]
pub fn set_size(master: &WinPtyHandle, size: Size) {
    let _ = master.resize(size.cols, size.rows);
}

/// Sends a hang-up to the session, as closing a terminal window does: to the
/// shell and to whatever has the terminal in the foreground.
#[cfg(unix)]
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

/// On Windows a pane is hung up by closing its pseudo-console, which tells the programs on it that their window is gone. The call returns at
/// once whatever they do with it (`WinPtyHandle::close`), and the number of the shell is not needed: the console knows its programs.
#[cfg(windows)]
pub fn hang_up(master: &WinPtyHandle, shell_pid: u32) {
    let _ = shell_pid;
    master.close();
}

/// Asks the programs of the pane to end, as a `kill` that says no signal does (`SIGTERM`), to the same two groups that `hang_up` reaches. It is the second word of a server that ends:
/// a program that turned the hang-up away (a shell that traps it, `nohup`, a daemon that reloads on it) mostly ends at this one, and what turns both away is ended by `kill`.
#[cfg(unix)]
pub fn terminate(master: &File, shell_pid: u32) {
    // SAFETY: as `hang_up`: signals to process groups, and a group that is gone is an error that is ignored.
    unsafe {
        let foreground = libc::tcgetpgrp(master.as_raw_fd());
        for group in [foreground, shell_pid as libc::pid_t] {
            if group > 1 {
                libc::killpg(group, libc::SIGTERM);
                libc::killpg(group, libc::SIGCONT);
            }
        }
    }
}

/// A pseudo-console has no second word between the hang-up (its closing) and the kill of the shell: the programs of it were told at the first, and are ended by the last.
#[cfg(windows)]
pub fn terminate(master: &WinPtyHandle, shell_pid: u32) {
    let _ = (master, shell_pid);
}

/// The last resort.
#[cfg(unix)]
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

/// On Windows the last resort ends the shell of the pane (`WinPtyHandle::kill`), and the call has no way to say that it could not: a shell that
/// has gone already is what was wanted.
#[cfg(windows)]
pub fn kill(master: &WinPtyHandle, shell_pid: u32) {
    let _ = shell_pid;
    master.kill();
}

/// How the wait for a shell to take the terminal over ended (`wait_for_prompt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellWait {
    /// The shell turned the echo off, which it does when it is ready to edit a line itself. Only a pty has an echo flag to read, so on Windows (a
    /// pseudo-console has none: `wait_for_prompt` says `Unknown` there) nothing says it.
    #[cfg(unix)]
    Ready,
    /// The echo was still on when the limit came: the shell is slow to start (its startup files take long), and what is typed now is echoed raw and
    /// read by the shell only when it has got through them.
    Slow,
    /// Nothing can be said: the settings could not be read (the pane is gone), or the terminal has no echo flag to read (a pseudo-console).
    Unknown,
}

/// Waits until the program on the pty has taken over the terminal, for at
/// most `limit`, and says how the wait ended. A shell that is ready for a command turns the terminal's
/// echo off so that it can edit the line itself; until then, anything typed
/// is echoed raw by the terminal driver and then drawn again by the shell.
#[cfg(unix)]
pub fn wait_for_prompt(master: &File, limit: std::time::Duration) -> ShellWait {
    waited_for_echo_off(limit, std::time::Duration::from_millis(8), || {
        // SAFETY: reads the settings of a descriptor we keep open into a
        // value we own; a failure just ends the wait.
        unsafe {
            let mut settings: libc::termios = std::mem::zeroed();
            (libc::tcgetattr(master.as_raw_fd(), &mut settings) == 0).then_some(settings.c_lflag & libc::ECHO == 0)
        }
    })
}

/// The loop of `wait_for_prompt` over any reading of the echo flag (`None`: it cannot be read), looking every `every` and at least once, so that a
/// test can tell it what the flag says and when.
#[cfg(unix)]
fn waited_for_echo_off(limit: std::time::Duration, every: std::time::Duration, mut echo_off: impl FnMut() -> Option<bool>) -> ShellWait {
    let started = std::time::Instant::now();
    loop {
        match echo_off() {
            None => return ShellWait::Unknown,
            Some(true) => return ShellWait::Ready,
            Some(false) => {}
        }
        if started.elapsed() >= limit {
            return ShellWait::Slow;
        }
        std::thread::sleep(every);
    }
}

/// How long the keys of a person wait for the program of a start line to take the terminal over (`wait_for_program`): longer than the wait for the prompt, for a shell on a busy computer
/// forks late; a line that starts no program (`cd`, a function of the shell's own) lets them go after it.
pub const FRONT_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// Waits, for at most `limit`, until the program that a line typed into the shell started has the terminal in front, and says whether it came: the foreground process group of the pty is no
/// longer the shell's own (`shell` is the number of the shell, the leader of its session and of its group). A shell's line editor takes whatever stands in the terminal's queue while it takes
/// the line (readline of bash does, and fish): keys typed right behind a line were read WITH it, kept for the shell's next prompt, and the program that the line started was given none
/// (seen on a hosted Linux runner, bash 5.2: `keys_typed_before_the_agents_screen_reach_it_in_order`). Typed after the program is in front they stand in the queue of the program. False where
/// no program came in the time, or the terminal cannot be read (the pane is gone).
#[cfg(unix)]
pub fn wait_for_program(master: &File, shell: u32, limit: std::time::Duration) -> bool {
    waited_for_front(limit, std::time::Duration::from_millis(5), || {
        crate::procinfo::foreground_group(master.as_raw_fd()).map(|group| group != shell as libc::pid_t)
    })
}

/// A pseudo-console keeps no queue for a line editor to empty into its own, and the console that the keys go to is the one of the program that is in front: nothing is waited for there.
#[cfg(windows)]
pub fn wait_for_program(master: &WinPtyHandle, shell: u32, limit: std::time::Duration) -> bool {
    let _ = (master, shell, limit);
    true
}

/// The loop of `wait_for_program` over any reading of whether a program is in front (`None`: it cannot be read), looking every `every` and at least once.
#[cfg(unix)]
fn waited_for_front(limit: std::time::Duration, every: std::time::Duration, mut in_front: impl FnMut() -> Option<bool>) -> bool {
    let started = std::time::Instant::now();
    loop {
        match in_front() {
            None => return false,
            Some(true) => return true,
            Some(false) => {}
        }
        if started.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(every);
    }
}

/// A pseudo-console has no echo flag to read: whether the shell on it is ready is told by what it prints. The wait ends when the shell has begun
/// to print and has been quiet for a moment (it has drawn its prompt), or at `limit`, or when its screen has ended; which of them is not said.
#[cfg(windows)]
pub fn wait_for_prompt(master: &WinPtyHandle, limit: std::time::Duration) -> ShellWait {
    master.wait_for_output(limit);
    ShellWait::Unknown
}

/// Whether the program in the foreground of the pty waits for a password: it has switched the echo off and still reads a line, which is what
/// `sudo`, `ssh`, `gpg` and `read -s` do (`getpass` and `readpassphrase` clear `ECHO` and leave `ICANON`). A shell's own line editor and a screen
/// program (vim, htop, less) switch the echo off too, and the line mode with it: they are not password prompts and are not told as one. The
/// settings are read from the master, which has the slave's; nothing is written to them here, ever.
#[cfg(unix)]
pub fn waits_for_a_password(master: &File) -> bool {
    // SAFETY: reads the settings of a descriptor we keep open into a value we own; a failure is no.
    unsafe {
        let mut settings: libc::termios = std::mem::zeroed();
        libc::tcgetattr(master.as_raw_fd(), &mut settings) == 0 && echo_off_in_a_line(settings.c_lflag)
    }
}

/// What a pane on Windows says when asked whether its program waits for a password: it cannot tell (a pseudo-console has no terminal settings to
/// read), which is the answer that the Unix call gives too when it cannot read them, so nothing is told as a password prompt.
#[cfg(windows)]
pub fn waits_for_a_password(master: &WinPtyHandle) -> bool {
    let _ = master;
    false
}

/// The rule of `waits_for_a_password`, on the local flags of a terminal: the echo is off and the input is read a line at a time.
#[cfg(unix)]
fn echo_off_in_a_line(local_flags: libc::tcflag_t) -> bool {
    local_flags & libc::ECHO == 0 && local_flags & libc::ICANON != 0
}

/// Reads whatever is there, giving up after `timeout_ms` if there is nothing.
/// Returns `Ok(None)` on a timeout.
#[cfg(unix)]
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

/// A read of a pseudo-console that gives up after `timeout_ms`: `Ok(None)` if nothing came, as on Unix, and `Ok(Some(0))` when the screen has ended.
#[cfg(windows)]
pub fn read_timeout(file: &WinPtyHandle, buffer: &mut [u8], timeout_ms: i32) -> io::Result<Option<usize>> {
    Ok(file.read_timeout(buffer, timeout_ms))
}

/// What a wait for output of a terminal came to (`wait_readable`).
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// There is something to read, or the program has gone and the next read says so: a read now does not wait.
    Output,
    /// Nothing came in the time, or the wait was cut short by a signal.
    Idle,
    /// The system does not know how to wait for this descriptor (`POLLNVAL`): the only way to find out is to read, which may wait.
    Unknown,
}

/// Waits, for at most `timeout_ms` (a negative number: for as long as it takes), until a read of `file` would not wait, and holds nothing while it does. The reader of a pane waits here and takes the lock of
/// the pane only when there is something to read, so that whoever holds that lock holds every byte the program has printed: none is in a buffer of the reader that nobody can see.
#[cfg(unix)]
pub fn wait_readable(file: &File, timeout_ms: i32) -> io::Result<Heard> {
    let mut poll = libc::pollfd {
        fd: file.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid pollfd.
    let ready = unsafe { libc::poll(&mut poll, 1, timeout_ms) };
    if ready < 0 {
        let error = io::Error::last_os_error();
        return if error.kind() == io::ErrorKind::Interrupted { Ok(Heard::Idle) } else { Err(error) };
    }
    if ready == 0 {
        return Ok(Heard::Idle);
    }
    // A program that has ended is `POLLHUP` (with `POLLIN` where its last words are still there): both read at once, with the words or with the end.
    if poll.revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
        Ok(Heard::Output)
    } else {
        Ok(Heard::Unknown)
    }
}

/// Whether `fd` is still open in this program after another program is put over it (`exec`): by default a descriptor is not, and a swap of the server (`server_swap`) is the one place that wants some to be. Says
/// whether it could be set.
#[cfg(unix)]
pub fn keep_over_exec(fd: std::os::fd::RawFd, keep: bool) -> io::Result<()> {
    // SAFETY: plain fcntl calls on a descriptor number; a bad one is an error and nothing else.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFD);
        if flags < 0 {
            return Err(io::Error::last_os_error());
        }
        let wanted = if keep { flags & !libc::FD_CLOEXEC } else { flags | libc::FD_CLOEXEC };
        if wanted != flags && libc::fcntl(fd, libc::F_SETFD, wanted) < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// The master end of a terminal that an earlier image of this server held open and handed over, taken as the pane's own: it is made to close on exec again, which is what a descriptor of the server is, so that
/// no program the server starts from here on holds a terminal of another pane. Errors if the number is no terminal.
#[cfg(unix)]
pub fn adopt_master(fd: std::os::fd::RawFd) -> io::Result<File> {
    // SAFETY: a descriptor number is only asked about; a bad one is an error.
    if unsafe { libc::isatty(fd) } != 1 {
        return Err(io::Error::other(format!("descriptor {fd} is no terminal")));
    }
    keep_over_exec(fd, false)?;
    // SAFETY: it is open (it was just asked about) and nobody else in this image owns it: it came over the exec.
    Ok(unsafe { File::from_raw_fd(fd) })
}

/// Waits until the program with process number `pid`, a child of this process, has ended, and does not take its status: the program stays as it is, ended and not yet waited for, until a wait takes it. A server that is
/// to be put over by another build waits so, and takes the status only inside its gate (`server_swap`): a status that has been taken is gone with the image that is put over, and the new one could not ask for it. It
/// returns at once where there is no such child.
#[cfg(unix)]
pub fn wait_ended(pid: u32) {
    loop {
        // SAFETY: `info` is room for what the system writes and is not read; the program is waited for without being taken (`WNOWAIT`).
        let said = unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            libc::waitid(libc::P_PID, pid as libc::id_t, &mut info, libc::WEXITED | libc::WNOWAIT)
        };
        if said == 0 || io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return;
        }
    }
}

/// Windows has no turn of the server into another build, and its waiter takes the status as it always did.
#[cfg(not(unix))]
pub fn wait_ended(_pid: u32) {}

/// Waits for the end of the program with process number `pid`, a child of this process that this image did not start (the server was put over by a new build with the panes' programs running, `server_swap`, so
/// they are children of the process and no `Child` of this image's): the status it ended with, or `None` where there is no such child.
#[cfg(unix)]
pub fn wait_pid(pid: u32) -> Option<std::process::ExitStatus> {
    use std::os::unix::process::ExitStatusExt as _;
    loop {
        let mut status: libc::c_int = 0;
        // SAFETY: waits for one process of ours; the out-pointer is valid.
        let got = unsafe { libc::waitpid(pid as libc::pid_t, &mut status, 0) };
        if got == pid as libc::pid_t {
            return Some(std::process::ExitStatus::from_raw(status));
        }
        if got < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        }
        return None;
    }
}

/// The exit code of a finished child: its own, or 128 plus the signal.
#[cfg(unix)]
pub fn exit_code(status: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt as _;
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(-1)
}

/// The exit code of a finished child on Windows: its own, which is also what a program that was ended from outside leaves (there are no signals
/// to add 128 to).
#[cfg(windows)]
pub fn exit_code(status: std::process::ExitStatus) -> i32 {
    status.code().unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::io::Read as _;
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt as _;

    /// A program that is started from a thread that blocks the signal asked
    /// to end, and asks itself to end: how it fares, and what it said.
    #[cfg(unix)]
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

    /// fix217 (b878): a proxy is the person's, not the starter's. A Cursio that was started from a shell that exports one hands it to every pane's
    /// shell, and the shell's own startup files then say what it is in the pane; nothing here may take it out. Only names are looked at.
    #[cfg(unix)]
    #[test]
    fn a_proxy_that_cursio_began_with_is_not_the_starters_and_a_pane_keeps_it() {
        let names = ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "NO_PROXY", "http_proxy", "https_proxy", "all_proxy", "no_proxy"];
        for name in names {
            assert!(!belongs_to_the_starter(name), "{name} is taken out of a pane as if it were the starter's");
        }
        let mut command = Command::new("/usr/bin/env");
        forget_the_starter(&mut command, names.map(std::ffi::OsString::from));
        let forgotten: Vec<String> = command.get_envs().filter(|(_, value)| value.is_none()).map(|(name, _)| name.to_string_lossy().into_owned()).collect();
        assert!(forgotten.is_empty(), "a pane is told to forget {forgotten:?}");
    }

    /// Every value that a name has in an environment, whatever the case of the name (a program on Windows reads them so).
    fn values_of(environment: &[(std::ffi::OsString, std::ffi::OsString)], name: &str) -> Vec<String> {
        environment
            .iter()
            .filter(|(have, _)| have.to_string_lossy().eq_ignore_ascii_case(name))
            .map(|(_, value)| value.to_string_lossy().into_owned())
            .collect()
    }

    fn inherited(pairs: &[(&str, &str)]) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
        pairs.iter().map(|(name, value)| (std::ffi::OsString::from(*name), std::ffi::OsString::from(*value))).collect()
    }

    #[test]
    fn a_pane_on_windows_is_told_what_it_is_and_forgets_what_the_starter_said_whatever_the_case_of_the_name() {
        let plan = crate::shellint::Plan { env: vec![("PROMPT_COMMAND".into(), "mark".into())], ..Default::default() };
        let environment = pane_environment(
            inherited(&[
                ("Path", "C:\\tools"),
                ("term", "dumb"),
                ("No_Color", "1"),
                ("VSCODE_PID", "7"),
                ("CURSIO_SCRIPT", "go"),
                ("CURSIO_HOME", "C:\\cp\\home"),
                ("COMSPEC", "C:\\Windows\\System32\\cmd.exe"),
            ]),
            &[("CURSIO_PANE", "5".to_string())],
            &plan,
        );
        assert_eq!(values_of(&environment, "TERM"), ["xterm-256color"], "a name of another case is put again, not added to");
        assert_eq!(values_of(&environment, "COLORTERM"), ["truecolor"]);
        assert_eq!(values_of(&environment, "TERM_PROGRAM"), ["Cursio"]);
        assert_eq!(values_of(&environment, "TERM_PROGRAM_VERSION"), [env!("CARGO_PKG_VERSION")]);
        assert_eq!(values_of(&environment, "CURSIO_PANE"), ["5"]);
        assert_eq!(values_of(&environment, "PROMPT_COMMAND"), ["mark"]);
        assert_eq!(values_of(&environment, "PATH"), ["C:\\tools"], "what a person has is handed on");
        assert_eq!(values_of(&environment, "CURSIO_HOME"), ["C:\\cp\\home"]);
        assert_eq!(values_of(&environment, "COMSPEC"), ["C:\\Windows\\System32\\cmd.exe"]);
        for gone in ["NO_COLOR", "VSCODE_PID", "CURSIO_SCRIPT"] {
            assert!(values_of(&environment, gone).is_empty(), "{gone} reaches the pane");
        }
        assert!(values_of(&environment, "SHELL").is_empty(), "a Unix shell is not made up for a pane on Windows");
    }

    #[test]
    fn what_the_plan_of_a_shell_says_comes_last_and_what_the_caller_says_replaces_what_the_starter_had() {
        let plan = crate::shellint::Plan { env: vec![("ZDOTDIR".into(), "plan".into())], ..Default::default() };
        let environment = pane_environment(
            inherited(&[("zdotdir", "person"), ("EDITOR", "vim")]),
            &[("ZDOTDIR", "caller".to_string()), ("EDITOR", "ed".to_string()), ("SHELL", "C:\\git\\bash.exe".to_string())],
            &plan,
        );
        assert_eq!(values_of(&environment, "ZDOTDIR"), ["plan"]);
        assert_eq!(values_of(&environment, "EDITOR"), ["ed"]);
        assert_eq!(values_of(&environment, "SHELL"), ["C:\\git\\bash.exe"], "a caller that means SHELL is heard");
    }

    #[test]
    fn what_an_agent_reads_for_itself_is_the_persons_and_reaches_a_pane_where_the_ides_word_of_itself_does_not() {
        // The names that Cursor Agent reads: its own help names the key and the endpoint (`cursor-agent --help`), and the folders that it keeps its
        // login, its sessions and its data in are what a window reads too (`cursor_store::base`): a pane that does not see them looks in `~/.cursor`.
        for name in ["CURSOR_CONFIG_DIR", "CURSOR_DATA_DIR", "CURSOR_API_KEY", "CURSOR_API_ENDPOINT"] {
            assert!(!belongs_to_the_starter(name), "{name}");
        }
        // The folder that a card says an agent keeps its files in is never a word of whatever started Cursio, whatever the card is called.
        for vendor in crate::vendors::all() {
            for name in vendor.spec().config_env_vars {
                assert!(!belongs_to_the_starter(name), "{name}");
            }
        }
        // What the Cursor IDE and the hooks of Cursor Agent say about the session that they are in is not true in a pane, and a name that is new
        // with that prefix is the IDE's until a card says it is an agent's.
        for name in [
            "CURSOR_TRACE_ID",
            "CURSOR_AGENT",
            "CURSOR_PROJECT_DIR",
            "CURSOR_VERSION",
            "CURSOR_USER_EMAIL",
            "CURSOR_TRANSCRIPT_PATH",
            "CURSOR_CODE_REMOTE",
            "CURSOR_PLUGIN_ROOT",
            "CURSOR_SOMETHING_NEW",
        ] {
            assert!(belongs_to_the_starter(name), "{name}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_pane_that_is_started_is_told_to_forget_the_ides_words_and_keeps_the_ones_an_agent_reads() {
        let mut command = Command::new("/usr/bin/env");
        let names = ["HOME", "CURSOR_CONFIG_DIR", "CURSOR_TRACE_ID", "CURSOR_API_KEY", "CURSOR_AGENT", "CURSOR_DATA_DIR", "VSCODE_PID"].map(std::ffi::OsString::from);
        forget_the_starter(&mut command, names);
        // `env_remove` is what the command remembers of a name that it is told to forget: nothing is run.
        let mut forgotten: Vec<String> = command.get_envs().filter(|(_, value)| value.is_none()).map(|(name, _)| name.to_string_lossy().into_owned()).collect();
        forgotten.sort();
        assert_eq!(forgotten, ["CURSOR_AGENT", "CURSOR_TRACE_ID", "VSCODE_PID"]);
    }

    /// b856: a Cursio (or its server) started from the shell of a Claude Code session has that session's names, and no pane may carry them on. The
    /// program is given them in an environment of its own, so the process that runs the test is not changed, and only names are looked at.
    #[cfg(unix)]
    #[test]
    fn a_pane_started_under_a_claude_code_session_does_not_carry_its_names_on_and_keeps_a_persons_own() {
        let outer = crate::vendors::VendorId::Claude.spec().outer_session_env;
        assert!(outer.len() >= 10, "the card of Claude lists what its session leaves: {outer:?}");
        let mut command = Command::new("/bin/sh");
        command.env_clear().env("PATH", "/usr/bin:/bin");
        let mut given: Vec<std::ffi::OsString> = Vec::new();
        let stays = ["CLAUDE_CONFIG_DIR", "ANTHROPIC_API_KEY", "CODEX_HOME", "CLAUDE_CODE_MADE_UP_BY_THE_TEST", "OPENAI_API_KEY"];
        for name in outer.iter().chain(stays.iter()) {
            command.env(name, "a-value-of-the-test");
            given.push(std::ffi::OsString::from(name));
        }
        forget_the_starter(&mut command, given);
        let out = command.args(["-c", "env | cut -d= -f1"]).output().unwrap();
        let seen: Vec<String> = String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect();
        for name in outer {
            assert!(!seen.iter().any(|seen| seen == name), "the program of the pane still has {name}");
        }
        for name in stays {
            assert!(seen.iter().any(|seen| seen == name), "the program of the pane lost {name}, which is not a session's");
        }
    }

    #[cfg(unix)]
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
    fn a_shell_of_windows_is_named_by_its_file_without_the_folders_and_the_exe() {
        for (path, name) in [
            (r"C:\Windows\System32\cmd.exe", "cmd"),
            (r"C:\Program Files\PowerShell\7\pwsh.EXE", "pwsh"),
            ("C:/Program Files/Git/bin/bash.exe", "bash"),
            ("shéll.EXE", "shéll"),
            ("/usr/bin/zsh", "zsh"),
            ("fish", "fish"),
            ("cmd.exe", "cmd"),
            // Nothing to name: the command processor, which is what a Windows shell falls back to.
            (".exe", "cmd"),
            ("", "cmd"),
            (r"C:\tools\", "cmd"),
        ] {
            assert_eq!(shell_file_name(path), name, "{path}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_program_started_after_unblocking_signals_can_be_asked_to_end() {
        let (signal, said) = ask_to_end(true);
        assert_eq!(signal, Some(libc::SIGTERM));
        assert_eq!(said.trim(), "");
    }

    #[cfg(unix)]
    #[test]
    fn it_is_a_password_prompt_only_when_the_echo_is_off_and_the_input_is_still_read_by_the_line() {
        // (echo, line mode) -> a password prompt: a cooked terminal is not, a raw one is not, only the line with no echo is.
        for (echo, line, password) in [(true, true, false), (true, false, false), (false, false, false), (false, true, true)] {
            let mut flags: libc::tcflag_t = libc::ISIG | libc::IEXTEN;
            if echo {
                flags |= libc::ECHO | libc::ECHOE | libc::ECHOK;
            }
            if line {
                flags |= libc::ICANON;
            }
            assert_eq!(echo_off_in_a_line(flags), password, "echo {echo}, line mode {line}");
        }
        // `ECHONL` (the new line is still echoed) is the echo of a program that asks for a password and still shows the Return: the rule
        // reads `ECHO`, which is what such a program clears.
        assert!(echo_off_in_a_line(libc::ICANON | libc::ECHONL));
    }

    /// A shell on a pty of its own, and what the server would read of it: `master`. It is the one test that reads the settings of a real pty,
    /// so it needs a real pseudo-terminal, which a Mac of macOS 26 does not give a test (it does not start programs on a pty).
    #[cfg(unix)]
    #[test]
    fn a_pty_whose_program_reads_a_line_with_the_echo_off_is_a_password_prompt_and_a_raw_or_an_echoing_one_is_not() {
        use std::io::Write as _;
        use std::time::{Duration, Instant};
        let size = Size { cols: 80, rows: 24, cell_w: 8, cell_h: 16 };
        let plan = crate::shellint::prepare("/bin/sh", false);
        let spawned = spawn_shell("/bin/sh", None, size, &[], false, &plan).expect("a shell on a pty");
        let mut keyboard = spawned.master.try_clone().expect("the master, once more");
        // The state of the pty is asked every 20 ms until it is what is wanted, or `limit` is up.
        let becomes = |wanted: bool, limit: Duration| {
            let began = Instant::now();
            while began.elapsed() < limit {
                if waits_for_a_password(&spawned.master) == wanted {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            false
        };
        // A program that reads a password: echo off, line mode, for two seconds.
        keyboard.write_all(b"stty -echo; sleep 2; stty echo\n").unwrap();
        assert!(becomes(true, Duration::from_secs(8)), "the echo is off and the line is a line: a password prompt");
        assert!(becomes(false, Duration::from_secs(8)), "the echo is back: it is not any more");
        // A screen program: echo off and no line mode (raw). It never reads as a password prompt, for the whole second that it runs.
        keyboard.write_all(b"stty raw -echo; sleep 1; stty sane\n").unwrap();
        let began = Instant::now();
        let mut seen_as_prompt = false;
        while began.elapsed() < Duration::from_millis(1500) {
            seen_as_prompt |= waits_for_a_password(&spawned.master);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!seen_as_prompt, "a raw terminal with no echo is a screen program, not a password prompt");
        // The masters are closed BEFORE the shell is waited for: nothing here reads them, and a program that ends with unread output on
        // its terminal is not let go of (not reaped) until that output is read or the master is closed, so `wait` stood here for ever
        // on a Mac mini (macOS 15) while every assertion above had passed.
        let mut child = spawned.child;
        let _ = child.kill();
        drop(keyboard);
        drop(spawned.master);
        let _ = child.wait();
    }
}

#[cfg(all(test, windows))]
mod windows_tests;
#[cfg(all(test, windows))]
mod prompt_tests;
#[cfg(all(test, windows))]
mod profile_tests;
#[cfg(all(test, unix))]
mod shell_wait_tests;
#[cfg(all(test, unix))]
mod start_folder_tests;
#[cfg(all(test, unix))]
mod fork_race_tests;
