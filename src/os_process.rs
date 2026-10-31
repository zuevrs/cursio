//! Ending, asking after and grouping the programs that Cursio starts, in one place so that the rest of the code does not say `kill(2)`.
//!
//! macOS and Linux number a process, put the programs of a tree into a group that is signalled by one number, and end them by a signal. Windows has
//! a process number too (a `DWORD`), but no signals to send by it and no groups to signal: a tree is ended through a job object or a console
//! event, which is M4 of the Windows port. Until then each function here that cannot do its work on Windows says so with the words of
//! `os_pty::not_yet`, or, where the caller holds the `Child`, ends that child with `Child::kill`, which is the one thing `std` can do there.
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

/// Asks the process `pid` to stop what it is doing, as Ctrl-C does (`SIGINT`). Nothing in the crate sends it yet (the Stop of a Thread goes to the
/// agent by its own protocol); it is kept with the others so that the Windows twin, a console event, is shaped together with them.
#[allow(dead_code)]
#[cfg(unix)]
pub fn interrupt(pid: Pid) -> io::Result<()> {
    if pid <= 0 { return Err(no_such_process()); }
    signal_to(pid, libc::SIGINT)
}

/// A console event that interrupts a program by its number needs the console API (M4): until then it says so.
#[allow(dead_code)]
#[cfg(windows)]
pub fn interrupt(pid: Pid) -> io::Result<()> {
    let _ = pid;
    Err(crate::os_pty::not_yet("interrupting a program by its number"))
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

/// Whether a program is there needs `OpenProcess` and `GetExitCodeProcess` (M4); until then it cannot tell, and says no, as the Unix call does
/// for a process that it may not signal: a caller that waits for a program to go does not wait for ever.
#[cfg(windows)]
pub fn is_alive(pid: Pid) -> bool {
    let _ = pid;
    false
}

/// Whether the process `pid` is there, if the system can be asked: `Some(true)` for a process that is, as another user's is too (signal 0 that is
/// let through, or refused for want of the right to send it), `Some(false)` for one that is not or for a number that is no process (zero or less).
/// What looks at programs that it did not start (a session that says which process holds it, a lock that a program left) asks it, and each takes
/// `None` its own way: a lock that cannot be told of is not taken to be stale.
#[cfg(unix)]
pub fn seen(pid: Pid) -> Option<bool> {
    Some(pid > 0 && signal_to(pid, 0).map_or_else(|error| error.raw_os_error() == Some(libc::EPERM), |()| true))
}

/// Asking after a program by its number needs `OpenProcess` (M4), which also answers for one of another user; until then it cannot tell.
#[cfg(windows)]
pub fn seen(pid: Pid) -> Option<bool> {
    let _ = pid;
    None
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

/// Windows has no call that gives it in one step (the snapshot of the processes does, `CreateToolhelp32Snapshot`: M4), so until then it is `0`, the
/// number that no process has, and what looks for the agent above finds none.
#[cfg(windows)]
pub fn parent_id() -> u32 {
    0
}

/// Asks every program of the group `pgid` (the number of the one that began it, see `own_group`) to end (`SIGTERM`).
#[cfg(unix)]
pub fn terminate_group(pgid: Pid) -> io::Result<()> {
    if pgid <= 1 { return Err(no_such_process()); }
    signal_to(-pgid, libc::SIGTERM)
}

/// A group is ended on Windows through a job object (M4); there is none to signal yet, and it says so.
#[cfg(windows)]
pub fn terminate_group(pgid: Pid) -> io::Result<()> {
    let _ = pgid;
    Err(crate::os_pty::not_yet("ending a group of programs"))
}

/// Ends every program of the group `pgid` with no asking (`SIGKILL`).
#[cfg(unix)]
pub fn kill_hard_group(pgid: Pid) -> io::Result<()> {
    if pgid <= 1 { return Err(no_such_process()); }
    signal_to(-pgid, libc::SIGKILL)
}

/// As `terminate_group` on Windows.
#[cfg(windows)]
pub fn kill_hard_group(pgid: Pid) -> io::Result<()> {
    let _ = pgid;
    Err(crate::os_pty::not_yet("ending a group of programs"))
}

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

/// Whether anyone of a group is left needs the job object (M4); until then it cannot tell, and says no, as `is_alive` does.
#[cfg(windows)]
pub fn is_group_alive(pgid: Pid) -> bool {
    let _ = pgid;
    false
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
/// not a job object, so what it starts is still not ended with it (M4).
#[cfg(windows)]
pub fn own_group(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt as _;
    command.creation_flags(CREATE_NEW_PROCESS_GROUP)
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
/// that it starts opens a window, and none can ask a person on a console. It is not a job object, so what it starts is not ended with it (M4).
#[cfg(windows)]
pub fn lead_session(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt as _;
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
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
    fn a_program_that_is_interrupted_is_asked_by_its_number_and_a_number_that_is_not_a_process_is_refused() {
        let mut child = sleeper();
        // Whether it ends depends on how the tests were started (a program that was begun in the background of a shell may have the signal ignored),
        // so what is pinned is that it was sent, and the program is ended by the test either way.
        interrupt(child.id() as Pid).expect("a program that is there can be interrupted");
        kill_hard(child.id() as Pid).unwrap();
        child.wait().unwrap();
        for number in [0, -1, -4242] {
            assert!(interrupt(number).is_err() && terminate(number).is_err() && kill_hard(number).is_err(), "{number}");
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
        assert!(within(Duration::from_secs(5), || is_group_alive(leader.id() as Pid)), "the group is there");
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
        assert!(within(Duration::from_secs(10), || !is_group_alive(group)), "nobody of the group is left");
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
        assert!(within(Duration::from_secs(10), || !is_group_alive(group)), "nobody of the group is left");

        let mut alone = sleeper();
        terminate_child(&mut alone).expect("a child can be asked to end");
        assert_eq!(signal_of(&alone.wait().unwrap()), Some(libc::SIGTERM));
    }
}

/// Only a Windows build runs these; they compile away on the other systems.
#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    #[test]
    fn what_cannot_be_done_by_a_number_says_so_in_the_words_of_the_port() {
        for result in [interrupt(4242), terminate(4242), kill_hard(4242), terminate_group(4242), kill_hard_group(4242), hang_up_group(4242)] {
            let error = result.unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::Unsupported, "{error}");
            assert!(error.to_string().ends_with("is not available on Windows yet"), "{error}");
        }
        assert!(!is_alive(4242) && !is_group_alive(4242) && !exists(4242));
        assert_eq!(seen(4242), None, "it cannot be asked, which is not the same as no");
        assert_eq!(parent_id(), 0, "no process has the number 0");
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
