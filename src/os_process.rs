//! Ending, asking after and grouping the programs that Cursio starts, in one place so that the rest of the code does not say `kill(2)`.
//!
//! macOS and Linux number a process, put the programs of a tree into a group that is signalled by one number, and end them by a signal. Windows has
//! a process number too (a `DWORD`), but no signals to send by it and no groups to signal: the programs under one are found by the parent that the
//! system lists for each, and each is ended by itself (`kill_hard_group`, `is_group_alive`). Each function here that cannot do its work on Windows
//! yet (a program ended by its number alone, a group asked to end, a group hung up) says so with the words of `os_pty::not_yet`, or, where the caller
//! holds the `Child`, ends that child with `Child::kill`, which is the one thing `std` can do there.
//!
//! The Unix bodies are the `libc` calls that were written out at each place before, with one addition: a number that is not a process (zero or
//! less) is refused, because `kill(2)` takes zero for the caller's own group and `-1` for every process it may signal, and a group number of
//! `1` or less would be turned into those by the minus sign.
//!
//! These functions are called from a signal handler (`acp::cli::ended_by`), so a Unix body makes the one system call and builds no more than
//! an `io::Error` from the number that the system left: no allocation, no lock.

use std::io;
use std::process::{Child, Command, ExitStatus};

/// A process number as the system gives it out: `pid_t` on Unix, a `DWORD` read as `i32` on Windows (so that the `AtomicI32`s that hold one for
/// a signal handler are the same type on both).
#[cfg(unix)]
pub type Pid = libc::pid_t;
#[cfg(windows)]
pub type Pid = i32;

/// `CREATE_NEW_PROCESS_GROUP` of `CreateProcess`: the program is the root of a group of its own, which Ctrl-Break is sent to and not Ctrl-C.
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// `CREATE_NO_WINDOW` of `CreateProcess`: a console program gets a console that has no window, which what it starts shares, so that no window
/// flashes for each of them and nothing can ask a person on one.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// `DETACHED_PROCESS` of `CreateProcess`: the program has no console at all, which is not what `CREATE_NO_WINDOW` is (a console that has no window,
/// made for the program and shared with what it starts).
#[cfg(windows)]
const DETACHED_PROCESS: u32 = 0x0000_0008;

/// A signal to one process (`target` positive) or to a whole group (negative: the group whose number is the leader's), and what the system said.
#[cfg(unix)]
fn signal_to(target: Pid, signal: libc::c_int) -> io::Result<()> {
    // SAFETY: a plain kill(2); no memory is read or written, and it is async-signal-safe.
    if unsafe { libc::kill(target, signal) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// What a number that is no process is told: nothing is sent.
#[cfg(unix)]
fn no_such_process() -> io::Error {
    io::Error::from_raw_os_error(libc::ESRCH)
}

/// Asks the process `pid` to end (`SIGTERM`); a program may take its time or ignore it.
#[cfg(unix)]
pub fn terminate(pid: Pid) -> io::Result<()> {
    if pid <= 0 { return Err(no_such_process()); }
    signal_to(pid, libc::SIGTERM)
}

/// Ending a program by its number needs `OpenProcess` and `TerminateProcess` (M4): until then it says so. Where the caller holds the `Child`,
/// `terminate_child` ends it.
#[cfg(windows)]
pub fn terminate(pid: Pid) -> io::Result<()> {
    let _ = pid;
    Err(crate::os_pty::not_yet("ending a program by its number"))
}

/// Ends the process `pid` with no asking (`SIGKILL`).
#[cfg(unix)]
pub fn kill_hard(pid: Pid) -> io::Result<()> {
    if pid <= 0 { return Err(no_such_process()); }
    signal_to(pid, libc::SIGKILL)
}

/// The same as `terminate` on Windows: by its number alone, it needs the real one (M4).
#[cfg(windows)]
pub fn kill_hard(pid: Pid) -> io::Result<()> {
    let _ = pid;
    Err(crate::os_pty::not_yet("ending a program by its number"))
}

/// Whether the process `pid` is there: signal 0, which only asks. It says no too for a process that is there and that this program may not
/// signal, which is how every caller took it before.
#[cfg(unix)]
pub fn is_alive(pid: Pid) -> bool {
    pid > 0 && signal_to(pid, 0).is_ok()
}

/// Whether a program is there: what `seen` says, where a program that cannot be asked after is not there, as the Unix call says no for a process
/// that it may not signal. A caller that waits for a program to go does not wait for ever.
#[cfg(windows)]
pub fn is_alive(pid: Pid) -> bool {
    seen(pid) == Some(true)
}

/// Whether the process `pid` is there, if the system can be asked: `Some(true)` for a process that is, as another user's is too (signal 0 that is
/// let through, or refused for want of the right to send it), `Some(false)` for one that is not or for a number that is no process (zero or less).
/// What looks at programs that it did not start (a session that says which process holds it, a lock that a program left) asks it, and each takes
/// `None` its own way: a lock that cannot be told of is not taken to be stale.
#[cfg(unix)]
pub fn seen(pid: Pid) -> Option<bool> {
    Some(pid > 0 && signal_to(pid, 0).map_or_else(|error| error.raw_os_error() == Some(libc::EPERM), |()| true))
}

/// Asking after a program by its number: the system is asked to open it for the least that can be asked of it (see `windows_process`), and then whether it
/// still runs. A number that is no process (zero or less, or one that no program has) is not there; a program that is there and that the person is
/// not let to open (one that the system protects) is, as the program of another user is on a Unix; any other answer of the system is no answer.
#[cfg(windows)]
pub fn seen(pid: Pid) -> Option<bool> {
    if pid <= 0 {
        return Some(false);
    }
    windows_process::seen(pid as u32)
}

/// What the system is asked to know whether a program runs, by the number it has, and to end one.
#[cfg(windows)]
mod windows_process {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit_handle: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
        fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
        fn CloseHandle(object: *mut c_void) -> i32;
    }

    /// `PROCESS_QUERY_LIMITED_INFORMATION`: the right to ask whether a program runs and how it ended, which the system gives for a program of another
    /// user too, and which the fuller right to query it does not.
    const QUERY_LIMITED: u32 = 0x0000_1000;
    /// `PROCESS_TERMINATE`: the right to end a program.
    const TERMINATE: u32 = 0x0000_0001;
    /// The exit code of a program that is ended here: the one that `Child::kill` gives.
    const ENDED_WITH: u32 = 1;
    /// How many times what runs under a program is looked at again while it is being ended: a program that started another between the look and its end
    /// leaves one that the first look did not have, and the end is over when a look finds none that runs.
    const LOOKS: usize = 8;
    /// What `GetExitCodeProcess` says of a program that has not ended.
    const STILL_ACTIVE: u32 = 259;
    /// `ERROR_ACCESS_DENIED`: the program is there and is not opened.
    const ACCESS_DENIED: i32 = 5;
    /// `ERROR_INVALID_PARAMETER`: what `OpenProcess` says of a number that no program has.
    const INVALID_PARAMETER: i32 = 87;

    /// Whether the program with this number runs, or none when the system gave no answer. A program that ended is still there for as long as someone
    /// holds it open, and says that it has ended.
    pub fn seen(pid: u32) -> Option<bool> {
        // SAFETY: a plain call that is given numbers and no memory of this program's.
        let handle = unsafe { OpenProcess(QUERY_LIMITED, 0, pid) };
        if handle.is_null() {
            return match std::io::Error::last_os_error().raw_os_error() {
                Some(INVALID_PARAMETER) => Some(false),
                Some(ACCESS_DENIED) => Some(true),
                _ => None,
            };
        }
        let mut code = 0_u32;
        // SAFETY: `handle` is open and `code` can be written; the handle is closed once, here, and is not used again.
        let asked = unsafe { GetExitCodeProcess(handle, &mut code) } != 0;
        // SAFETY: as above.
        unsafe { CloseHandle(handle) };
        asked.then_some(code == STILL_ACTIVE)
    }

    /// What became of a program that was to be ended.
    enum Ended {
        /// It ran, and it is told to end.
        Yes,
        /// It was not there to end: it had ended, or the number is no program's.
        NotThere,
        /// It is there, and the system will not let this program end it.
        Refused(std::io::Error),
    }

    /// A program opened to be ended: with the right to end it and to ask whether it still runs. It is closed when this is dropped.
    struct Opened(*mut c_void);

    impl Opened {
        /// The program `pid`, or what the system said: `INVALID_PARAMETER` for a number that is no program's, `ACCESS_DENIED` for one that it protects.
        fn to_end(pid: u32) -> std::io::Result<Opened> {
            // SAFETY: a plain call that is given numbers and no memory of this program's.
            let handle = unsafe { OpenProcess(TERMINATE | QUERY_LIMITED, 0, pid) };
            if handle.is_null() { Err(std::io::Error::last_os_error()) } else { Ok(Opened(handle)) }
        }

        /// Whether it has not ended. One that has, and that someone holds open, says so by its exit code.
        fn runs(&self) -> bool {
            let mut code = 0_u32;
            // SAFETY: the handle is open and `code` can be written.
            let asked = unsafe { GetExitCodeProcess(self.0, &mut code) } != 0;
            asked && code == STILL_ACTIVE
        }

        /// Ends it, and what the system said.
        fn end(&self) -> std::io::Result<()> {
            // SAFETY: the handle is open, and it was opened with the right to end the program.
            if unsafe { TerminateProcess(self.0, ENDED_WITH) } != 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
        }
    }

    impl Drop for Opened {
        fn drop(&mut self) {
            // SAFETY: the handle is closed once, here, and is not used again.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// Ends the program `pid` if it runs.
    fn end(pid: u32) -> Ended {
        match Opened::to_end(pid) {
            Err(error) if error.raw_os_error() == Some(INVALID_PARAMETER) => Ended::NotThere,
            Err(error) => Ended::Refused(error),
            Ok(program) if !program.runs() => Ended::NotThere,
            Ok(program) => program.end().map_or_else(Ended::Refused, |()| Ended::Yes),
        }
    }

    /// Ends the program `root` and every program that runs under it, the one that leads first, so that none starts more as the others go. What a program
    /// started between the look at what runs and its end is found by looking again. This program is never one of them. It is an error where none was
    /// there to end (nobody of the group is left), and where the system would end none of what is there.
    pub fn end_tree(root: u32) -> std::io::Result<()> {
        let own = std::process::id();
        let (mut ended, mut refused) = (0_usize, None);
        for _ in 0..LOOKS {
            let mut found_one = false;
            for pid in std::iter::once(root).chain(crate::procinfo::descendants(root)).filter(|pid| *pid != own) {
                match end(pid) {
                    Ended::Yes => {
                        ended += 1;
                        found_one = true;
                    }
                    Ended::NotThere => {}
                    Ended::Refused(error) => {
                        refused.get_or_insert(error);
                    }
                }
            }
            if !found_one {
                break;
            }
        }
        match (ended, refused) {
            (0, Some(error)) => Err(error),
            (0, None) => Err(std::io::Error::from(std::io::ErrorKind::NotFound)),
            _ => Ok(()),
        }
    }

    /// Whether the program `root` or any program that runs under it is there to be ended: one that the system does not let this program end is not, as a
    /// signal to a program of another user is refused on a Unix, and a caller that waits for a group to go would wait for one that it can do nothing about.
    pub fn any_runs(root: u32) -> bool {
        std::iter::once(root).chain(crate::procinfo::descendants(root)).any(|pid| Opened::to_end(pid).is_ok_and(|program| program.runs()))
    }
}

/// `seen`, for a caller to whom a program that cannot be asked after is not there.
pub fn exists(pid: Pid) -> bool {
    seen(pid).unwrap_or(false)
}

/// The number of the process that started this one, which is what a hook of an agent that runs outside Cursio starts from to find the agent above it.
#[cfg(unix)]
pub fn parent_id() -> u32 {
    std::os::unix::process::parent_id()
}

/// Windows has no call that gives it in one step, and the list of the programs that the system gives does (`procinfo::program_list`, a snapshot): this program is looked for in
/// it. It is `0`, the number that no process has, where it is not in the list (the list could not be had), and what looks for the agent above finds none.
#[cfg(windows)]
pub fn parent_id() -> u32 {
    let own = std::process::id();
    crate::procinfo::program_list().into_iter().find(|(pid, ..)| *pid == own).map_or(0, |(_, parent, _)| parent)
}

/// Asks every program of the group `pgid` (the number of the one that began it, see `own_group`) to end (`SIGTERM`).
#[cfg(unix)]
pub fn terminate_group(pgid: Pid) -> io::Result<()> {
    if pgid <= 1 { return Err(no_such_process()); }
    signal_to(-pgid, libc::SIGTERM)
}

/// Windows has nothing to ask a group with (a console event reaches the programs that share a console, and these have none of their own), so it says so,
/// and a caller that has given its grace goes on to `kill_hard_group`, which does end the group there.
#[cfg(windows)]
pub fn terminate_group(pgid: Pid) -> io::Result<()> {
    let _ = pgid;
    Err(crate::os_pty::not_yet("asking a group of programs to end"))
}

/// Ends every program of the group `pgid` with no asking (`SIGKILL`).
#[cfg(unix)]
pub fn kill_hard_group(pgid: Pid) -> io::Result<()> {
    if pgid <= 1 { return Err(no_such_process()); }
    signal_to(-pgid, libc::SIGKILL)
}

/// Ends the program that leads the group `pgid` (`own_group` and `lead_session` make a program the root of a group of its own, and its number is the group's)
/// and every program that runs under it, with no asking. Windows has no group to signal, so what runs under a program is found by the parent that the system
/// lists for each (which it keeps when the parent has ended: a leader that is gone leaves its programs to be ended all the same), and each is ended by
/// `TerminateProcess`, as `taskkill /T /F` does it, with no program started. A job object would hold a group in the system's own way, but only a program that
/// was put in one as it began, and what calls this has started its program with `Command`, which puts it in none. As on a Unix, the number is to be of a
/// program that has not been waited for yet, or another program may have it by now. The numbers of the system's own programs (the idle process and the system
/// itself) are no group, and this program is never ended. An error says that nobody of the group was there to end, or that the system would end none of them.
#[cfg(windows)]
pub fn kill_hard_group(pgid: Pid) -> io::Result<()> {
    if pgid <= SYSTEM_PROCESSES {
        return Err(io::Error::from(io::ErrorKind::NotFound));
    }
    windows_process::end_tree(pgid as u32)
}

/// The numbers up to this one are the system's own on Windows (the idle process is 0 and the system itself is 4), and no group.
#[cfg(windows)]
const SYSTEM_PROCESSES: Pid = 4;

/// Says to every program of the group `pgid` that its terminal is gone (`SIGHUP`), and lets one that was stopped go on to hear it (`SIGCONT`).
#[cfg(unix)]
pub fn hang_up_group(pgid: Pid) -> io::Result<()> {
    if pgid <= 1 { return Err(no_such_process()); }
    let hung = signal_to(-pgid, libc::SIGHUP);
    let went_on = signal_to(-pgid, libc::SIGCONT);
    hung.and(went_on)
}

/// Windows has no hang-up: the programs of a console hear that it is closed when it is (`ClosePseudoConsole`, M4).
#[cfg(windows)]
pub fn hang_up_group(pgid: Pid) -> io::Result<()> {
    let _ = pgid;
    Err(crate::os_pty::not_yet("hanging up a group of programs"))
}

/// Whether anyone of the group `pgid` is left: signal 0 to the group, which only asks.
#[cfg(unix)]
pub fn is_group_alive(pgid: Pid) -> bool {
    pgid > 1 && signal_to(-pgid, 0).is_ok()
}

/// Whether the program that leads the group, or one that runs under it, is there to be ended (`kill_hard_group` says how what runs under a program is found).
/// The number of a program that no longer runs and has none under it is nobody's, as it is on a Unix, and so is the number of one that the system does not let
/// this program end, as a Unix says no for a group that it may not signal.
#[cfg(windows)]
pub fn is_group_alive(pgid: Pid) -> bool {
    pgid > SYSTEM_PROCESSES && windows_process::any_runs(pgid as u32)
}

/// Asks the program that `child` is to end (`SIGTERM`).
#[cfg(unix)]
pub fn terminate_child(child: &mut Child) -> io::Result<()> {
    terminate(child.id() as Pid)
}

/// There is no asking on Windows: the child is ended at once, which is what `Child::kill` does and the one thing `std` can do there.
#[cfg(windows)]
pub fn terminate_child(child: &mut Child) -> io::Result<()> {
    child.kill()
}

/// Makes the program that `command` starts the leader of a group of its own, so that everything it starts can be ended with it by `terminate_group`
/// and `kill_hard_group`, and a signal meant for this program's group does not reach it.
#[cfg(unix)]
pub fn own_group(command: &mut Command) -> &mut Command {
    use std::os::unix::process::CommandExt as _;
    command.process_group(0)
}

/// On Windows the program is the root of a new process group (`CREATE_NEW_PROCESS_GROUP`): a console event can then be sent to it alone. It is
/// not in a job object, so what it starts is not ended when it ends, but by `kill_hard_group`, which is given its number. It has a console with no
/// window (`CREATE_NO_WINDOW`) too: it is a helper of a program with no console of its own, and a console program that is started from one opens a
/// window on the screen for as long as it lives.
#[cfg(windows)]
pub fn own_group(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt as _;
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
}

/// Starts the program of `command` so that it outlives the console and the window that started it: no console at all (`DETACHED_PROCESS`), so that
/// closing the console it was started from does not end it, and a process group of its own, so that a Ctrl+C typed there does not reach it. It is
/// what the standalone server is started with (`server::start_daemon`), and a test starts one the same way.
#[cfg(windows)]
pub fn detached(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt as _;
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS)
}

/// Makes the program that `command` starts the leader of a session and of a group of its own, with the signal mask of a program that is run from a
/// terminal: it has no terminal that a program of it (git, ssh, a sign-in) could ask a person on, a signal meant for this program does not reach it,
/// and all of it can be ended with `terminate_group` and `kill_hard_group`.
#[cfg(unix)]
pub fn lead_session(command: &mut Command) -> &mut Command {
    use std::os::unix::process::CommandExt as _;
    // SAFETY: only `setsid` and the signal mask, which are async-signal-safe, are touched between fork and exec.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            crate::pty::unblock_signals();
            Ok(())
        });
    }
    command
}

/// On Windows the program is the root of a group of its own and has a console with no window (`CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW`): nothing
/// that it starts opens a window, and none can ask a person on a console. It is not in a job object, so what it starts is not ended when it ends, but by
/// `kill_hard_group`, which is given its number.
#[cfg(windows)]
pub fn lead_session(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt as _;
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
}

/// A small program that holds the group of programs of a command to the one that started it, so that nothing of the group outlives that one: see
/// `guard_group`.
#[cfg(unix)]
pub struct GroupGuard {
    /// The holder: a shell that has joined the group and waits for the line to close.
    holder: Child,
    /// The write end of the pipe that the holder reads. The system closes it when the program that has it is gone, however it went.
    line: Option<std::process::ChildStdin>,
}

/// What the holder runs (`sh`, whose `read` and `kill` are its own, so that it starts nothing else): it reads one line of its standard input, a pipe
/// that nobody writes to, so it waits until the write end is closed. A line that comes is the word that the holding is over, and it ends by itself; the
/// end of the pipe with no line is the word that the program that held the other end is gone, and it ends the whole group, itself with it (`$1` is
/// the group's number; `kill -s KILL -- "-$1"` is the form that `dash`, `bash` and the `sh` of macOS all take).
#[cfg(unix)]
const HOLDER: &str = "IFS= read -r line && exit 0; kill -s KILL -- \"-$1\" 2>/dev/null; exit 0";

/// How long a holder that has been told to end is waited for: it ends in a few milliseconds, and one that cannot is not waited for longer.
#[cfg(unix)]
const HOLDER_WAIT: std::time::Duration = std::time::Duration::from_millis(500);

/// Waits for `child` to end for at most `within`, looking every 2 ms; it takes the child's end, so that none is left behind as a zombie.
#[cfg(unix)]
fn wait_a_little(child: &mut Child, within: std::time::Duration) {
    let until = std::time::Instant::now() + within;
    while child.try_wait().is_ok_and(|status| status.is_none()) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// Holds the group `pgid` to this program, so that its programs do not outlive it whatever happens to it, SIGKILL included, which no code of this
/// program can answer (b798: a command of the client's terminal ran on when `cursio acp` was killed outright). A holder of its own joins the group as
/// one of its members and reads a pipe whose write end is this program's: when the system closes it, the holder ends the group. Nothing else can be
/// done on a Mac, which has no way for a child to be told that its parent is gone (Linux has `PR_SET_PDEATHSIG`, and that for the thread that began
/// the child). The holder is a member of the group, so it is signalled with the rest when the group is ended by any other way, and it takes nothing of
/// this program's environment. It is an error where there is no group to join (its leader is gone and nobody else is in it) or the holder could not
/// start: the caller goes on without one.
#[cfg(unix)]
pub fn guard_group(pgid: Pid) -> io::Result<GroupGuard> {
    use std::os::unix::process::CommandExt as _;
    if pgid <= 1 { return Err(no_such_process()); }
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", HOLDER, "cursio-holder", &pgid.to_string()])
        .env_clear()
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(pgid);
    let mut holder = command.spawn()?;
    let line = holder.stdin.take();
    Ok(GroupGuard { holder, line })
}

#[cfg(unix)]
impl GroupGuard {
    /// Lets go of the group: the holder is told that the holding is over and ends by itself, and what is left of the group is as it was. For a command
    /// whose leader has ended: what it left running is no longer held to anything.
    pub fn stand_down(mut self) {
        if let Some(mut line) = self.line.take() {
            use std::io::Write as _;
            let _ = line.write_all(b"\n");
        }
        wait_a_little(&mut self.holder, HOLDER_WAIT);
    }
}

#[cfg(unix)]
impl Drop for GroupGuard {
    /// Closing the line with nothing said on it is what tells the holder to end the group: a guard that is dropped while its group runs ends it.
    fn drop(&mut self) {
        drop(self.line.take());
        wait_a_little(&mut self.holder, HOLDER_WAIT);
    }
}

/// There is no holder on Windows: a group is ended through a job object (M4), which ends its programs when the last handle to it is closed, and that
/// is the way to do this there.
#[cfg(windows)]
pub struct GroupGuard;

#[cfg(windows)]
impl GroupGuard {
    pub fn stand_down(self) {}
}

/// Holding a group to the program that started it needs the job object (M4); until then it says so, and the caller goes on without one.
#[cfg(windows)]
pub fn guard_group(pgid: Pid) -> io::Result<GroupGuard> {
    let _ = pgid;
    Err(crate::os_pty::not_yet("holding a group of programs to the one that started it"))
}

/// The signal that ended a program, if one did and it did not end by itself with a code.
#[cfg(unix)]
pub fn signal_of(status: &ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt as _;
    status.signal()
}

/// A program on Windows is never ended by a signal: it has an exit code, and none was left by one.
#[cfg(windows)]
pub fn signal_of(status: &ExitStatus) -> Option<i32> {
    let _ = status;
    None
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    /// A program that does nothing for a long while, in a group of its own, and ends only by what the test does.
    fn sleeper() -> Child {
        let mut command = Command::new("sleep");
        command.arg("60").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        own_group(&mut command).spawn().expect("sleep starts")
    }

    fn within(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
        let until = Instant::now() + limit;
        while Instant::now() < until {
            if done() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        done()
    }

    /// The status of `child` once it has ended, looking every 10 ms for `limit`; none if it is still there.
    fn ended_within(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
        let until = Instant::now() + limit;
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                return Some(status);
            }
            if Instant::now() >= until {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_group_that_is_held_is_ended_when_the_guard_is_dropped_which_is_what_the_closing_of_its_line_does_when_the_program_that_held_it_is_killed() {
        let mut child = sleeper();
        let pgid = child.id() as Pid;
        let guard = guard_group(pgid).expect("the group is there to be joined");
        assert!(is_group_alive(pgid), "it runs, and the holder is one of it");
        drop(guard);
        let Some(status) = ended_within(&mut child, crate::testkit::slack_for(Duration::from_secs(3))) else {
            let _ = kill_hard_group(pgid);
            panic!("the group was still running 3 s after the line of its holder was closed");
        };
        assert_eq!(signal_of(&status), Some(libc::SIGKILL), "it was ended by a kill, whole: {status:?}");
        assert!(within(crate::testkit::slack_for(Duration::from_secs(3)), || !is_group_alive(pgid)), "nobody of the group is left, the holder with them");
    }

    #[test]
    fn a_guard_that_stands_down_leaves_the_group_running_as_it_was_and_leaves_nothing_of_its_own_in_it() {
        let mut child = sleeper();
        let pgid = child.id() as Pid;
        guard_group(pgid).expect("the group is there to be joined").stand_down();
        std::thread::sleep(Duration::from_millis(300));
        assert!(child.try_wait().unwrap().is_none(), "the group is as it was: the program of it still runs");
        assert!(is_group_alive(pgid));
        kill_hard(pgid).unwrap();
        child.wait().unwrap();
        assert!(within(crate::testkit::slack_for(Duration::from_secs(3)), || !is_group_alive(pgid)), "only the sleeper was left in the group: the holder is gone");
    }

    #[test]
    fn a_number_that_is_no_group_is_not_held_and_a_group_that_is_not_there_is_an_error_and_not_a_hang() {
        for number in [-5, 0, 1] {
            assert!(guard_group(number).is_err(), "{number}");
        }
        assert!(guard_group(2_000_000_000).is_err(), "a number that no process has");
    }

    #[test]
    fn a_program_that_is_asked_to_end_ends_by_the_signal_that_asks_and_is_then_not_there() {
        let mut child = sleeper();
        let pid = child.id() as Pid;
        assert!(is_alive(pid), "it runs");
        terminate(pid).expect("it can be asked");
        let status = child.wait().unwrap();
        assert_eq!(signal_of(&status), Some(libc::SIGTERM), "{status:?}");
        assert!(!is_alive(pid), "it was waited for, so it is gone");
        assert!(terminate(pid).is_err() && kill_hard(pid).is_err(), "what is gone cannot be asked");
    }

    #[test]
    fn a_program_that_is_ended_hard_ends_by_a_kill_and_one_that_ended_by_itself_has_no_signal() {
        let mut child = sleeper();
        kill_hard(child.id() as Pid).unwrap();
        assert_eq!(signal_of(&child.wait().unwrap()), Some(libc::SIGKILL));
        let finished = Command::new("sh").args(["-c", "exit 3"]).status().unwrap();
        assert_eq!((finished.code(), signal_of(&finished)), (Some(3), None));
    }

    #[test]
    fn a_number_that_is_not_a_process_or_a_group_is_refused_and_is_not_alive() {
        for number in [0, -1, -4242] {
            assert!(terminate(number).is_err() && kill_hard(number).is_err(), "{number}");
            assert!(!is_alive(number), "{number}");
        }
        for number in [-1, 0, 1] {
            assert!(terminate_group(number).is_err() && kill_hard_group(number).is_err() && hang_up_group(number).is_err(), "{number}");
            assert!(!is_group_alive(number), "{number}");
        }
    }

    /// The shell starts a program that stays and waits for it: two programs of one group, whose leader is the shell.
    fn group_of_two() -> Child {
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 60 & wait"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let leader = own_group(&mut command).spawn().expect("sh starts");
        assert!(within(crate::testkit::slack_for(Duration::from_secs(5)), || is_group_alive(leader.id() as Pid)), "the group is there");
        leader
    }

    #[test]
    fn a_group_is_ended_whole_by_its_leaders_number_and_nobody_of_it_is_left() {
        let mut leader = group_of_two();
        let group = leader.id() as Pid;
        terminate_group(group).expect("a group that is there can be asked to end");
        assert_eq!(signal_of(&leader.wait().unwrap()), Some(libc::SIGTERM));
        // The program it started is of the group and was asked too; one that is still there is ended hard, which is what a caller does after its grace.
        let _ = kill_hard_group(group);
        assert!(within(crate::testkit::slack_for(Duration::from_secs(10)), || !is_group_alive(group)), "nobody of the group is left");
    }

    #[test]
    fn the_parent_is_the_process_that_started_this_one() {
        // SAFETY: getppid takes nothing and cannot fail.
        assert_eq!(parent_id(), unsafe { libc::getppid() } as u32);
        assert!(parent_id() > 0);
    }

    #[test]
    fn a_program_that_leads_a_session_is_the_leader_of_a_session_and_a_group_of_its_own() {
        let mut command = Command::new("sleep");
        command.arg("60").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = lead_session(&mut command).spawn().expect("sleep starts");
        let pid = child.id() as Pid;
        // SAFETY: plain questions about a process that this test started and has not waited for.
        let (session, group) = unsafe { (libc::getsid(pid), libc::getpgid(pid)) };
        let _ = kill_hard(pid);
        child.wait().unwrap();
        assert_eq!((session, group), (pid, pid), "a session and a group of its own, numbered by the program");
    }

    #[test]
    fn a_process_is_there_by_its_number_and_a_number_that_is_not_a_process_is_not() {
        let mut child = sleeper();
        let pid = child.id() as Pid;
        assert!(exists(pid) && exists(std::process::id() as Pid), "programs that run are there");
        assert_eq!((seen(pid), seen(std::process::id() as Pid)), (Some(true), Some(true)));
        let _ = kill_hard(pid);
        child.wait().unwrap();
        assert!(!exists(pid), "what was waited for is gone");
        for number in [0, -1, 0x7fff_fff0] {
            assert_eq!((exists(number), seen(number)), (false, Some(false)), "{number}");
        }
    }

    #[test]
    fn a_group_that_is_hung_up_is_told_so_and_a_child_alone_is_asked_by_the_child() {
        let mut leader = group_of_two();
        let group = leader.id() as Pid;
        // Whether it ends by it depends on how the tests were started (a hang-up may be ignored by what began them), so what is pinned is that
        // it was sent; the group is ended hard either way.
        hang_up_group(group).expect("a group that is there can be hung up");
        let _ = kill_hard_group(group);
        leader.wait().unwrap();
        assert!(within(crate::testkit::slack_for(Duration::from_secs(10)), || !is_group_alive(group)), "nobody of the group is left");

        let mut alone = sleeper();
        terminate_child(&mut alone).expect("a child can be asked to end");
        assert_eq!(signal_of(&alone.wait().unwrap()), Some(libc::SIGTERM));
    }
}

/// Only a Windows build runs these; they compile away on the other systems.
#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use std::path::Path;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    #[test]
    fn what_cannot_be_done_by_a_number_says_so_in_the_words_of_the_port() {
        for result in [terminate(4242), kill_hard(4242), terminate_group(4242), hang_up_group(4242)] {
            let error = result.unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::Unsupported, "{error}");
            assert!(error.to_string().ends_with("is not available on Windows yet"), "{error}");
        }
        assert!(!is_group_alive(NOBODY));
    }

    /// The parent of this program is told by the list of the programs that the system gives (`procinfo::program_list`), as the parent of any other is: it was `0` (no program has
    /// that number, and what looked for the agent above a hook found none), and a hook that runs outside a pane begins from it now (build228 t2).
    #[test]
    fn the_parent_of_this_program_is_told_by_the_list_of_the_programs_as_the_parent_of_another_is() {
        let own = std::process::id();
        let parent = parent_id();
        assert_ne!(parent, 0, "this program is in the list, and so is the one that started it");
        assert_ne!(parent, own, "a program is not its own parent");
        // A program that this one starts is listed under this one, by the name of its file as a person says it.
        let mut child = Command::new("cmd.exe").args(["/d", "/c", "pause"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("cmd starts");
        let started = child.id();
        let listed = crate::procinfo::program_list();
        let _ = child.kill();
        let _ = child.wait();
        let row = listed.into_iter().find(|(pid, ..)| *pid == started).map(|(_, parent, name)| (parent, name));
        assert_eq!(row, Some((own, "cmd".to_string())));
    }

    /// A number that no program has: the system gives out multiples of four, and none that is near this one. (A small number such as 4242 may be a program of
    /// the person's, or the system's own, on a machine that runs it, and a test that ends by number must never be given one.)
    const NOBODY: Pid = 0x7FFF_FFFC;

    /// A stand-in program (a PowerShell script, as the stand-ins of an agent are on Windows) that starts `ping`, a program of the system's that runs for a
    /// minute and is a program of its own, tells in `told` the number that `ping` has, and then does `then`. The program is the leader of a group of its own.
    fn starter(dir: &Path, name: &str, then: &str, told: &Path) -> Child {
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        let body = format!(
            "$child = Start-Process -FilePath '{system}\\System32\\PING.EXE' -ArgumentList '-n','60','127.0.0.1' -PassThru -WindowStyle Hidden\nSet-Line {} ([string]$child.Id)\n{then}\n",
            crate::testkit::agent_program::quoted(&told.display().to_string())
        );
        let words = crate::testkit::agent_program::staged_powershell(dir, name, &body);
        let mut command = Command::new(&words[0]);
        command.args(&words[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        own_group(&mut command).spawn().expect("PowerShell starts")
    }

    /// The number that the stand-in wrote of the program it started, once it has written the whole line.
    fn number_told(told: &Path) -> Pid {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        loop {
            if let Some(number) = std::fs::read_to_string(told).ok().filter(|text| text.ends_with('\n')).and_then(|text| text.trim().parse::<Pid>().ok()) {
                return number;
            }
            assert!(Instant::now() < until, "the stand-in did not say which program it started");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Whether the program is gone within `limit` (stretched on a busy machine): it cannot be opened, or it has ended.
    fn gone_within(number: Pid, limit: Duration) -> bool {
        let until = Instant::now() + crate::testkit::slack_for(limit);
        while Instant::now() < until {
            if seen(number) == Some(false) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        seen(number) == Some(false)
    }

    #[test]
    fn a_group_is_ended_whole_by_its_leaders_number_the_leader_and_the_program_it_started_and_no_other() {
        let scratch = crate::testkit::scratch::Scratch::new("os-process-group");
        let told = scratch.create().join("child");
        let mut leader = starter(scratch.create(), "leader", "Start-Sleep -Seconds 60", &told);
        let group = leader.id() as Pid;
        let child = number_told(&told);
        // A program that is no part of the group: the group is ended by its number, and not by what is there.
        let mut other = Command::new("cmd");
        other.args(["/C", "ping -n 60 127.0.0.1 > NUL"]);
        let mut bystander = own_group(&mut other).spawn().expect("cmd starts");
        let apart = bystander.id() as Pid;
        assert_eq!((seen(group), seen(child), seen(apart)), (Some(true), Some(true), Some(true)), "all three run");
        assert!(is_group_alive(group) && is_group_alive(apart));

        kill_hard_group(group).expect("a group that is there is ended");

        assert!(gone_within(group, Duration::from_secs(5)), "the leader of the group is still there");
        assert!(gone_within(child, Duration::from_secs(5)), "the program that the leader started outlived it");
        assert!(!is_group_alive(group), "nobody of the group is left");
        assert_eq!(leader.wait().unwrap().code(), Some(1), "the leader was ended, and did not end by itself");
        assert_eq!((seen(apart), bystander.try_wait().unwrap().is_none()), (Some(true), true), "a program of another group is left running");
        kill_hard_group(apart).expect("the other group is ended the same way");
        assert!(gone_within(apart, Duration::from_secs(5)));
        let _ = bystander.wait();
    }

    #[test]
    fn what_a_leader_left_running_is_ended_by_its_number_when_the_leader_is_gone_and_a_group_with_nobody_in_it_is_an_error() {
        let scratch = crate::testkit::scratch::Scratch::new("os-process-orphan");
        let told = scratch.create().join("child");
        let mut leader = starter(scratch.create(), "leaves", "exit 0", &told);
        let group = leader.id() as Pid;
        let child = number_told(&told);
        assert_eq!(leader.wait().unwrap().code(), Some(0));
        // The leader is gone and its number is held (by `leader`), so no program has it: what it started is under it still.
        assert_eq!((seen(group), seen(child)), (Some(false), Some(true)));
        assert!(is_group_alive(group), "a program of the group runs, though its leader does not");

        kill_hard_group(group).expect("what is left of a group is ended");

        assert!(gone_within(child, Duration::from_secs(5)), "what the leader left running was not ended");
        assert!(!is_group_alive(group));
        assert_eq!(kill_hard_group(group).unwrap_err().kind(), io::ErrorKind::NotFound, "nobody is left to end");
    }

    #[test]
    fn a_number_that_is_no_group_is_refused_and_is_not_alive() {
        for number in [-5, 0, 1, 4] {
            assert_eq!(kill_hard_group(number).unwrap_err().kind(), io::ErrorKind::NotFound, "{number}");
            assert!(!is_group_alive(number), "{number}");
        }
        assert_eq!(kill_hard_group(NOBODY).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(!is_group_alive(NOBODY));
    }

    #[test]
    fn a_program_is_there_by_its_number_while_it_runs_and_a_number_that_no_program_has_is_not() {
        let own = std::process::id() as Pid;
        assert_eq!((seen(own), is_alive(own), exists(own)), (Some(true), true, true), "this program runs");
        for number in [0, -1, 0x7fff_fff0] {
            assert_eq!((seen(number), is_alive(number), exists(number)), (Some(false), false, false), "{number}");
        }
        let mut command = Command::new("cmd");
        command.args(["/C", "ping -n 60 127.0.0.1 > NUL"]);
        let mut child = command.spawn().expect("cmd starts");
        let pid = child.id() as Pid;
        assert_eq!((seen(pid), is_alive(pid)), (Some(true), true), "a program that was started and has not ended runs");
        terminate_child(&mut child).expect("a child can be ended");
        child.wait().unwrap();
        // The child is still held open here, so the system still has it and says that it ended: the same answer as for a number it does not have.
        assert_eq!((seen(pid), is_alive(pid), exists(pid)), (Some(false), false, false), "a program that ended is not there");
    }

    #[test]
    fn a_program_that_leads_a_session_starts_with_a_console_that_has_no_window() {
        let mut command = Command::new("cmd");
        command.args(["/C", "exit 0"]);
        let status = lead_session(&mut command).status().expect("cmd starts");
        assert!(status.success());
    }

    #[test]
    fn a_child_is_ended_by_the_one_thing_std_can_do_and_a_program_never_ends_by_a_signal() {
        let mut command = Command::new("cmd");
        command.args(["/C", "ping -n 60 127.0.0.1 > NUL"]);
        let mut child = own_group(&mut command).spawn().expect("cmd starts");
        terminate_child(&mut child).expect("a child can be ended");
        let status = child.wait().unwrap();
        assert!(!status.success());
        assert_eq!(signal_of(&status), None);
    }
}
