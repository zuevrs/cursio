//! Ending, asking after and grouping the programs that Cursio starts, in one place so that the rest of the code does not say `kill(2)`.
//!
//! macOS and Linux number a process, put the programs of a tree into a group that is signalled by one number, and end them by a signal. Windows has
//! a process number too (a `DWORD`), but no signals to send by it and no groups to signal. A program is ended there by `TerminateProcess` (`kill_hard`), after
//! a Ctrl-Break where one can be sent to it (`terminate`: a program that leads a group of its own and shares this program's console, which a program that
//! `own_group` starts does not, for it has a console of its own). A group is a job object where a caller holds it to itself (`guard_group`): ending the job
//! ends every program in it, and closing it does too, so they go with this program however it went. A group that nobody holds is found by the parent that
//! the system lists for each program under its leader, and each is ended by itself (`kill_hard_group`, `is_group_alive`). Windows has no word to say to a
//! program that shares no console with this one, so asking a group to end (`terminate_group`) and hanging it up (`hang_up_group`) are the same as ending it,
//! unless Ctrl-Break can be sent; what a caller does after its grace (`kill_hard_group`) finds nobody left. Where the caller holds the `Child`,
//! `terminate_child` ends that child with `Child::kill`, which is the one thing `std` can do for it there.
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

/// What a number that is no process is told: nothing is done. `io_words::why` says of it what it says of a program that is not there.
#[cfg(windows)]
fn no_such_process() -> io::Error {
    io::Error::from(io::ErrorKind::NotFound)
}

/// Asks the process `pid` to end (`SIGTERM`); a program may take its time or ignore it.
#[cfg(unix)]
pub fn terminate(pid: Pid) -> io::Result<()> {
    if pid <= 0 { return Err(no_such_process()); }
    signal_to(pid, libc::SIGTERM)
}

/// Asks the program `pid` to end: it is sent Ctrl-Break where one can be sent to it (it leads a group of its own and shares this program's console), and
/// otherwise it is ended at once, for Windows has no word to ask a program that shares no console with this one (see `kill_hard`). A number that is no
/// program (zero or less, one that no program has, one that has ended) is `NotFound`, as `ESRCH` is on a Unix, and a program that this one is not let to end
/// (a protected one, one of another user, this program itself) is refused with `PermissionDenied`, which `io_words::why` words as a Unix words `EPERM`.
#[cfg(windows)]
pub fn terminate(pid: Pid) -> io::Result<()> {
    if pid <= 0 {
        return Err(no_such_process());
    }
    windows_process::ask_to_end(pid as u32)
}

/// Ends the process `pid` with no asking (`SIGKILL`).
#[cfg(unix)]
pub fn kill_hard(pid: Pid) -> io::Result<()> {
    if pid <= 0 { return Err(no_such_process()); }
    signal_to(pid, libc::SIGKILL)
}

/// Ends the program `pid` at once, with `TerminateProcess` and with no asking: the program is opened for the right to end it and nothing more, and one
/// that has ended already (a number that is held open still, for its exit code) is not there. It ends with the code 1, which `Child::kill` gives. What the
/// program started goes on (`kill_hard_group` ends those too). The errors are those of `terminate`.
#[cfg(windows)]
pub fn kill_hard(pid: Pid) -> io::Result<()> {
    if pid <= 0 {
        return Err(no_such_process());
    }
    windows_process::end_one(pid as u32)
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

/// What the system is asked to know whether a program runs, by the number it has, to end one, to send a console event to a group and to hold a group in a job.
#[cfg(windows)]
mod windows_process {
    use std::ffi::c_void;
    use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit_handle: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
        fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
        fn CloseHandle(object: *mut c_void) -> i32;
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn GetHandleInformation(object: *mut c_void, flags: *mut u32) -> i32;
        fn SetHandleInformation(object: *mut c_void, mask: u32, flags: u32) -> i32;
        #[cfg(test)]
        fn IsProcessInJob(process: *mut c_void, job: *mut c_void, result: *mut i32) -> i32;
    }

    /// `PROCESS_QUERY_LIMITED_INFORMATION`: the right to ask whether a program runs and how it ended, which the system gives for a program of another
    /// user too, and which the fuller right to query it does not.
    const QUERY_LIMITED: u32 = 0x0000_1000;
    /// `PROCESS_TERMINATE`: the right to end a program.
    const TERMINATE: u32 = 0x0000_0001;
    /// `PROCESS_SET_QUOTA`: the right to put a program in a job, which is the one more right that holding it takes.
    const SET_QUOTA: u32 = 0x0000_0100;
    /// `CTRL_BREAK_EVENT`: what a console sends to a group that was started with `CREATE_NEW_PROCESS_GROUP`, and the programs in it can take or end on (Ctrl-C
    /// is not sent to a group, and is ignored by one that was started so).
    const CTRL_BREAK_EVENT: u32 = 1;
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
    /// What `GetStdHandle` is asked for the standard input, output and error output (minus 10, 11 and 12 as the unsigned number that a call takes).
    const STANDARD: [u32; 3] = [-10i32 as u32, -11i32 as u32, -12i32 as u32];
    /// `HANDLE_FLAG_INHERIT`: a program that is started with the handles of this one inherited (which `Command::spawn` always asks for) gets a copy of
    /// this handle, at the number that it has here.
    const HANDLE_FLAG_INHERIT: u32 = 1;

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

    /// A program opened for what is to be done to it: the least rights that the call takes. It is closed when this is dropped.
    struct Opened(OwnedHandle);

    impl Opened {
        /// The program `pid` with these rights, or what the system said: `INVALID_PARAMETER` for a number that is no program's, `ACCESS_DENIED` for one that
        /// it protects.
        fn with(access: u32, pid: u32) -> std::io::Result<Opened> {
            // SAFETY: a plain call that is given numbers and no memory of this program's.
            let handle = unsafe { OpenProcess(access, 0, pid) };
            if handle.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            // SAFETY: the handle was just opened, is the caller's alone, and is closed once, by the `OwnedHandle`.
            Ok(Opened(unsafe { OwnedHandle::from_raw_handle(handle) }))
        }

        /// The program `pid` with the right to end it and to ask whether it still runs, and no more.
        fn to_end(pid: u32) -> std::io::Result<Opened> {
            Opened::with(TERMINATE | QUERY_LIMITED, pid)
        }

        /// The program `pid` with what putting it in a job takes (`PROCESS_SET_QUOTA` and `PROCESS_TERMINATE`), and the right to ask whether it still runs.
        fn to_hold(pid: u32) -> std::io::Result<Opened> {
            Opened::with(SET_QUOTA | TERMINATE | QUERY_LIMITED, pid)
        }

        /// Whether it has not ended. One that has, and that someone holds open, says so by its exit code.
        fn runs(&self) -> bool {
            let mut code = 0_u32;
            // SAFETY: the handle is open and `code` can be written.
            let asked = unsafe { GetExitCodeProcess(self.0.as_raw_handle(), &mut code) } != 0;
            asked && code == STILL_ACTIVE
        }

        /// Whether it is the program that began at `began`, where that is told (`procinfo::descendants`): a number is given to another program once the one that
        /// had it has ended, and a number that was listed a moment ago may open a program that is not the one that was listed. Nothing told is the number of the
        /// program that a caller names, which is whatever has it. The handle is what makes the answer sure: a program that is open is not given to another.
        fn began_at(&self, began: Option<u64>) -> bool {
            began.is_none_or(|began| crate::procinfo::began_by_handle(self.0.as_raw_handle()) == Some(began))
        }

        /// Ends it, and what the system said.
        fn end(&self) -> std::io::Result<()> {
            // SAFETY: the handle is open, and it was opened with the right to end the program.
            if unsafe { TerminateProcess(self.0.as_raw_handle(), ENDED_WITH) } != 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
        }
    }

    /// Ends the program `pid` if it runs, and, where `began` says when the program that was listed under this number began, if it is that one (`Opened::began_at`).
    fn end(pid: u32, began: Option<u64>) -> Ended {
        match Opened::to_end(pid) {
            Err(error) if error.raw_os_error() == Some(INVALID_PARAMETER) => Ended::NotThere,
            Err(error) => Ended::Refused(error),
            Ok(program) if !program.began_at(began) || !program.runs() => Ended::NotThere,
            Ok(program) => program.end().map_or_else(Ended::Refused, |()| Ended::Yes),
        }
    }

    /// Ends the one program `pid`, and says what a caller by number is told: `NotFound` for a program that is not there, the system's refusal for one that this
    /// program may not end, and a refusal for this program itself, which no caller by number means to end.
    pub fn end_one(pid: u32) -> std::io::Result<()> {
        if pid == std::process::id() {
            return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        }
        match end(pid, None) {
            Ended::Yes => Ok(()),
            Ended::NotThere => Err(std::io::Error::from(std::io::ErrorKind::NotFound)),
            Ended::Refused(error) => Err(error),
        }
    }

    /// The leaders of the groups that were asked after by the number of the program that leads each, each held open for a while from the first look at it. A group
    /// is ended by the number of its leader, and a number is given to another program once the one that had it has ended and no handle to it is open: the thread
    /// that waits for an agent's program closes its handle the moment it has ended, and a program that began since would be taken for the leader and ended in its
    /// place, and what the leader left running would be skipped as the children of a program that began after them. A handle that stays open keeps the number the
    /// leader's, ended or not, as a group's number is a leader's on a Unix for as long as anyone of the group is left.
    static LEADERS: Mutex<Vec<(u32, OwnedHandle, Instant)>> = Mutex::new(Vec::new());
    /// How many leaders are held: the oldest is let go of for another.
    const LEADERS_MOST: usize = 64;
    /// How long a leader is held: a group is ended within a few seconds of its first look.
    const LEADER_HELD: Duration = Duration::from_secs(60);

    /// The table of the leaders. It is a list of numbers and handles that a panic cannot leave half made.
    fn leaders_table() -> MutexGuard<'static, Vec<(u32, OwnedHandle, Instant)>> {
        LEADERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Holds the program that has the number `root` open for `LEADER_HELD`, if it is not held already: the first look at a group is when the leader is there,
    /// since a caller asks after a group before it ends the leader.
    fn hold_leader(root: u32) {
        let mut table = leaders_table();
        table.retain(|(_, _, at)| at.elapsed() < LEADER_HELD);
        if table.iter().any(|(number, ..)| *number == root) {
            return;
        }
        if let Ok(program) = Opened::with(QUERY_LIMITED, root) {
            if table.len() >= LEADERS_MOST {
                table.remove(0);
            }
            table.push((root, program.0, Instant::now()));
        }
    }

    /// The programs of the group `root` that a look finds: the one that leads, by the number that the caller gives, and what runs under it with the tick at which
    /// each began (`procinfo::descendants`). The number is held open by the first look (`hold_leader`). This program is never one of them.
    fn members(root: u32) -> Vec<(u32, Option<u64>)> {
        hold_leader(root);
        let own = std::process::id();
        let under = crate::procinfo::descendants(root).into_iter().map(|(pid, began)| (pid, Some(began)));
        std::iter::once((root, None)).chain(under).filter(|(pid, _)| *pid != own).collect()
    }

    /// Whether the number `root` is held open as a leader's: what a test asks of a group that was looked at.
    #[cfg(test)]
    pub fn leader_is_held(root: u32) -> bool {
        leaders_table().iter().any(|(number, ..)| *number == root)
    }

    /// Whether the program `pid` shares the console of this one, which is a list of the numbers of the programs that are attached to it (empty where this program
    /// has no console: a window with no console, a service). A console event reaches only the programs of such a list.
    pub fn shares_console(pid: u32) -> bool {
        let mut list = vec![0_u32; 32];
        loop {
            // SAFETY: `list` has room for the count that is given, and the call writes no more.
            let count = unsafe { GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32) } as usize;
            if count == 0 {
                return false;
            }
            if count <= list.len() {
                return list[..count].contains(&pid);
            }
            // More programs than there was room for: the count that the system gave is what room there is to make (and a few more may have come meanwhile).
            list.resize(count + 8, 0);
        }
    }

    /// Sends Ctrl-Break to the group whose leader is `leader`, and says whether it was sent. It is sent only where it can be heard: the leader is attached
    /// to the console of this program (a program that `own_group` starts has a console of its own, and is not). Whether the leader began a group of its own, which
    /// is what makes the event reach it and not every program of this console, is for the caller to know (`own_group` is what makes it so), and that it
    /// was sent is no sign that the group took it: it is asked, as a Unix asks with `SIGTERM`.
    fn breaks_to(leader: u32) -> bool {
        // SAFETY: a plain call that is given numbers and no memory of this program's.
        leader != std::process::id() && shares_console(leader) && unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, leader) } != 0
    }

    /// Asks the program `pid` to end: Ctrl-Break where it can be sent (`breaks_to`), and otherwise it is ended at once, as a program that shares no console with
    /// this one cannot be told anything else.
    pub fn ask_to_end(pid: u32) -> std::io::Result<()> {
        if breaks_to(pid) { Ok(()) } else { end_one(pid) }
    }

    /// Asks every program of the group `leader` to end, as `ask_to_end` asks the one.
    pub fn ask_group(leader: u32) -> std::io::Result<()> {
        if breaks_to(leader) { Ok(()) } else { end_group(leader) }
    }

    /// A group of programs held in one job: the job ends every program in it when it is ended, and when its last handle is closed, which is when the program
    /// that holds it is gone, however it went.
    pub struct Job(OwnedHandle);

    impl Job {
        /// Whether any program is left in it.
        fn runs(&self) -> bool {
            crate::os_conpty::job_runs(&self.0).is_some_and(|runs| runs > 0)
        }

        /// The numbers of the programs that are in it and run, whatever became of the program that started each; none where the system cannot say.
        fn pids(&self) -> Vec<u32> {
            crate::os_conpty::job_pids(&self.0).unwrap_or_default()
        }

        /// Ends every program that is in it, and what they start in the meantime goes in it too, so that none is left.
        fn ends(&self) -> std::io::Result<()> {
            crate::os_conpty::terminate_job(&self.0, ENDED_WITH)
        }

        /// Takes off what makes it end its programs when it is closed.
        fn lets_go(&self) -> std::io::Result<()> {
            crate::os_conpty::let_go_of_job(&self.0)
        }
    }

    /// The groups that are held, by the number of the program that leads each, for what ends a group by that number (`kill_hard_group`).
    static HELD: Mutex<Vec<(u32, Arc<Job>)>> = Mutex::new(Vec::new());

    /// The table of the groups that are held. It is a list of numbers and handles that a panic cannot leave half made.
    fn held_table() -> MutexGuard<'static, Vec<(u32, Arc<Job>)>> {
        HELD.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The job that holds the group `leader`, if one does.
    fn held(leader: u32) -> Option<Arc<Job>> {
        held_table().iter().find(|(number, _)| *number == leader).map(|(_, job)| Arc::clone(job))
    }

    /// Holds the group of the program `leader` to this program: one job that has the leader and, at once, every program that runs under it, and that every
    /// one of them starts from then on joins by itself. An error says that there is nothing to hold (nobody of the group is left, which is what a group that
    /// has ended is), or what the system said of the one that it would not put in.
    pub fn hold(leader: u32) -> std::io::Result<Arc<Job>> {
        let job = Arc::new(Job(crate::os_conpty::make_job()?));
        let (mut tried, mut refused) = (Vec::<u32>::new(), None);
        for _ in 0..LOOKS {
            // The leader first, so that what it starts from now on joins the job by itself, and what it started before is put in by its number. A look
            // that finds a program that was not tried is followed by another, for what that program started while this one went on.
            let pass: Vec<(u32, Option<u64>)> = members(leader).into_iter().filter(|(pid, _)| !tried.contains(pid)).collect();
            if pass.is_empty() {
                break;
            }
            for (pid, began) in pass {
                tried.push(pid);
                match Opened::to_hold(pid) {
                    Ok(program) if !program.began_at(began) || !program.runs() => {}
                    Ok(program) => {
                        if let Err(error) = crate::os_conpty::assign_to_job(&job.0, &program.0) {
                            refused.get_or_insert(error);
                        }
                    }
                    Err(error) if error.raw_os_error() == Some(INVALID_PARAMETER) => {}
                    Err(error) => {
                        refused.get_or_insert(error);
                    }
                }
            }
        }
        if !job.runs() {
            return Err(refused.unwrap_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound)));
        }
        let mut table = held_table();
        table.retain(|(number, _)| *number != leader);
        table.push((leader, Arc::clone(&job)));
        Ok(job)
    }

    /// Lets the job go from the table of the groups that are held, if it is the one of this leader.
    fn unhold(leader: u32, job: &Arc<Job>) {
        held_table().retain(|(number, held)| *number != leader || !Arc::ptr_eq(held, job));
    }

    /// What a holder that is dropped does: the group is no longer held, and every program of it is ended.
    pub fn release(leader: u32, job: &Arc<Job>) {
        unhold(leader, job);
        let _ = job.ends();
    }

    /// What a holder that stands down does: the group is no longer held, and what is in it goes on, with nothing that ends it with this program.
    pub fn let_go(leader: u32, job: &Arc<Job>) {
        unhold(leader, job);
        let _ = job.lets_go();
    }

    /// Ends every program of the group `leader`: those of the job that holds it, where one does (a group that was held is ended whole by the system, and
    /// what a program of it started a moment ago is not missed), and then each of what runs under the leader, which is how a group that nobody holds is ended.
    pub fn end_group(leader: u32) -> std::io::Result<()> {
        let by_job = held(leader).is_some_and(|job| job.runs() && job.ends().is_ok());
        match end_tree(leader) {
            Err(_) if by_job => Ok(()),
            ended => ended,
        }
    }

    /// Whether a program of the group `leader` is left: one that the job that holds it still has, and else any that runs under the leader (`any_runs`).
    pub fn group_runs(leader: u32) -> bool {
        held(leader).is_some_and(|job| job.runs()) || any_runs(leader)
    }

    /// The numbers of the programs that the job that holds the group `leader` has and that run: the leader's own among them while it runs, and those whose parent has ended, which no
    /// look at the parents reaches. None where nothing holds the group.
    pub fn held_pids(leader: u32) -> Vec<u32> {
        held(leader).map_or_else(Vec::new, |job| job.pids())
    }

    /// When the program `pid` began, as `procinfo::descendants` tells it: what a test asks to know that a number is still the program that it was.
    #[cfg(test)]
    pub fn began(pid: u32) -> Option<u64> {
        Opened::with(QUERY_LIMITED, pid).ok().and_then(|program| crate::procinfo::began_by_handle(program.0.as_raw_handle()))
    }

    /// Ends the program `pid` as `end_one` does, if it is the one that began at `began`: what a test asks of a number that another program has.
    #[cfg(test)]
    pub fn end_one_that_began(pid: u32, began: u64) -> Option<bool> {
        match end(pid, Some(began)) {
            Ended::Yes => Some(true),
            Ended::NotThere => Some(false),
            Ended::Refused(_) => None,
        }
    }

    /// Whether the job that holds the group `leader` has the program `pid` in it: what a test asks of a program that was started after the group was held.
    #[cfg(test)]
    pub fn holds(leader: u32, pid: u32) -> bool {
        let (Some(job), Ok(program)) = (held(leader), Opened::with(QUERY_LIMITED, pid)) else {
            return false;
        };
        let mut inside = 0_i32;
        // SAFETY: two handles that are open for the call, and a flag that can be written.
        let asked = unsafe { IsProcessInJob(program.0.as_raw_handle(), job.0.as_raw_handle(), &mut inside) } != 0;
        asked && inside != 0
    }

    /// Ends the program `root` and every program that runs under it, the one that leads first, so that none starts more as the others go. What a program
    /// started between the look at what runs and its end is found by looking again. This program is never one of them. It is an error where none was
    /// there to end (nobody of the group is left), and where the system would end none of what is there.
    pub fn end_tree(root: u32) -> std::io::Result<()> {
        let (mut ended, mut refused) = (0_usize, None);
        for _ in 0..LOOKS {
            let mut found_one = false;
            for (pid, began) in members(root) {
                match end(pid, began) {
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
        members(root).into_iter().any(|(pid, began)| Opened::to_end(pid).is_ok_and(|program| program.began_at(began) && program.runs()))
    }

    /// The program that started this one, as `watch_parent` finds it.
    pub enum Parent {
        /// It could not be told which program that is, or the system would not let it be asked after: it is never said to be gone.
        Unknown,
        /// It had ended already when it was first looked for, or the number is one that a program that began after this one has.
        Gone,
        /// It is held open: a number is given to another program once the one that had it has ended and nobody holds it open, and a handle that is open is never given.
        Open(OwnedHandle),
    }

    /// Holds the program `parent`, which started this one, open for as long as the result is kept, to ask whether it still runs. A number that no program has, or one
    /// that a program has that began after this one (it could not have started it: the one that did has ended, and the number was given to another), is a parent that is
    /// gone; a program that the system will not let this one open is one that cannot be asked after, and is never said to be gone.
    pub fn watch_parent(parent: u32) -> Parent {
        match watch_program(parent) {
            Parent::Open(handle) => {
                let own = Opened::with(QUERY_LIMITED, std::process::id()).ok().and_then(|own| crate::procinfo::began_by_handle(own.0.as_raw_handle()));
                let theirs = crate::procinfo::began_by_handle(handle.as_raw_handle());
                if matches!((own, theirs), (Some(own), Some(theirs)) if theirs > own) { Parent::Gone } else { Parent::Open(handle) }
            }
            other => other,
        }
    }

    /// Holds the program `pid` open for as long as the result is kept, to ask whether it still runs: the part of `watch_parent` that is true of any program, which a test
    /// that watches one it started asks for (what began after this one is no parent of it, and is a program like any other there).
    pub fn watch_program(pid: u32) -> Parent {
        if pid == 0 {
            return Parent::Unknown;
        }
        match Opened::with(QUERY_LIMITED, pid) {
            Ok(program) => Parent::Open(program.0),
            Err(error) if error.raw_os_error() == Some(INVALID_PARAMETER) => Parent::Gone,
            Err(_) => Parent::Unknown,
        }
    }

    /// Whether the program that `watch_parent` found has ended.
    pub fn parent_is_gone(parent: &Parent) -> bool {
        match parent {
            Parent::Unknown => false,
            Parent::Gone => true,
            Parent::Open(handle) => {
                let mut code = 0_u32;
                // SAFETY: the handle is open for as long as `parent` is, and `code` can be written.
                let asked = unsafe { GetExitCodeProcess(handle.as_raw_handle(), &mut code) } != 0;
                asked && code != STILL_ACTIVE
            }
        }
    }

    /// Held by the one that has the standard handles out of what a started program inherits, so that two starts at once, in two threads, do not find each
    /// other's change and put back what is not theirs to put back.
    static WITHHELD: Mutex<()> = Mutex::new(());

    /// The standard handles that `withhold_standard_handles` took out of what a program that this one starts inherits. Dropping it puts them back.
    pub struct Withheld {
        handles: Vec<*mut c_void>,
        _alone: MutexGuard<'static, ()>,
    }

    /// Makes the standard input, output and error output of this program not inheritable until the result is dropped. `Command::spawn` starts a program with
    /// every inheritable handle that this one has, whatever the program is given as its own, and what a shell makes for a command that it runs (the write end
    /// of the pipe of `$(...)`, the pipes of the tool of an agent) is inheritable: a program that stays, as the server does, would hold it for as long as it
    /// lives, and what reads the other end of the pipe would not see the end of the file until then. The handles that a program is given as its own (`Stdio`)
    /// are copies that are made for it, and are not these. A standard handle that this program has none of (a window that no console started), or one that
    /// is not inheritable already, is left as it is.
    pub fn withhold_standard_handles() -> Withheld {
        let alone = WITHHELD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut handles = Vec::new();
        for which in STANDARD {
            // SAFETY: a plain call that is given a number and no memory of this program's.
            let handle = unsafe { GetStdHandle(which) };
            // None, or `INVALID_HANDLE_VALUE` (minus one): this program has no such handle.
            if handle.is_null() || handle as isize == -1 {
                continue;
            }
            let mut flags = 0_u32;
            // SAFETY: `flags` can be written, and the handle is only asked about.
            let inheritable = unsafe { GetHandleInformation(handle, &mut flags) } != 0 && flags & HANDLE_FLAG_INHERIT != 0;
            // SAFETY: one flag of the handle is changed, which closes nothing and moves nothing.
            if inheritable && unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) } != 0 {
                handles.push(handle);
            }
        }
        Withheld { handles, _alone: alone }
    }

    impl Drop for Withheld {
        fn drop(&mut self) {
            for handle in &self.handles {
                // SAFETY: as above; a handle that was closed meanwhile is refused, and nothing comes of that.
                unsafe { SetHandleInformation(*handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
            }
        }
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

/// A look at the program that started this one, for a program that is to end with it (the holder of a warm adapter, which the window starts). A Unix gives a program whose parent
/// has ended the parent that took it over, so the number changes; Windows gives it none, the number it has stays the dead program's, and so what is held is the program itself,
/// by its handle, which tells when it has ended and cannot be given to another.
pub struct ParentWatch {
    #[cfg(unix)]
    was: u32,
    #[cfg(windows)]
    parent: windows_process::Parent,
}

impl ParentWatch {
    /// The program that started this one, as it is now.
    pub fn of_this_program() -> ParentWatch {
        #[cfg(unix)]
        {
            ParentWatch { was: parent_id() }
        }
        #[cfg(windows)]
        {
            ParentWatch { parent: windows_process::watch_parent(parent_id()) }
        }
    }

    /// The program `pid`, as a program of its own that this one watches: what a test asks, with a program it started.
    #[cfg(all(windows, test))]
    pub(crate) fn of_program(pid: u32) -> ParentWatch {
        ParentWatch { parent: windows_process::watch_program(pid) }
    }

    /// Whether the program that started this one has ended.
    pub fn is_gone(&self) -> bool {
        #[cfg(unix)]
        {
            parent_id() != self.was
        }
        #[cfg(windows)]
        {
            windows_process::parent_is_gone(&self.parent)
        }
    }
}

/// Asks every program of the group `pgid` (the number of the one that began it, see `own_group`) to end (`SIGTERM`).
#[cfg(unix)]
pub fn terminate_group(pgid: Pid) -> io::Result<()> {
    if pgid <= 1 { return Err(no_such_process()); }
    signal_to(-pgid, libc::SIGTERM)
}

/// Asks every program of the group `pgid` to end. The only word that Windows has for a group is Ctrl-Break, which a console sends to the group that began
/// with `own_group` and shares this program's console (`CREATE_NO_WINDOW` gives a program a console of its own, and the event does not reach it); a group that
/// cannot be told so is ended at once, the job that holds it (`guard_group`) first and then each program under the leader (`kill_hard_group`). A caller
/// that has given its grace goes on to `kill_hard_group` all the same and finds nobody left. The numbers that are no group are `NotFound`, as they are for `kill_hard_group`.
#[cfg(windows)]
pub fn terminate_group(pgid: Pid) -> io::Result<()> {
    if pgid <= SYSTEM_PROCESSES {
        return Err(no_such_process());
    }
    windows_process::ask_group(pgid as u32)
}

/// Ends every program of the group `pgid` with no asking (`SIGKILL`).
#[cfg(unix)]
pub fn kill_hard_group(pgid: Pid) -> io::Result<()> {
    if pgid <= 1 { return Err(no_such_process()); }
    signal_to(-pgid, libc::SIGKILL)
}

/// Ends the program that leads the group `pgid` (`own_group` and `lead_session` make a program the root of a group of its own, and its number is the group's)
/// and every program that runs under it, with no asking. A group that a caller holds to itself (`guard_group`) is a job, and ending the job ends every program
/// in it, those that started a moment ago too; every group is also ended by what runs under the leader, which is found by the parent that the system lists for
/// each program (and keeps when the parent has ended: a leader that is gone leaves its programs to be ended all the same), each by `TerminateProcess` once it is
/// opened and found to be the one that was listed, as `taskkill /T /F` does it, with no program started. The first look at a group by its number holds the leader
/// open for a minute, so that the number is not given to another program while the group is asked after and ended, as a group's number is not on a Unix while
/// anyone of it is left; a leader that has been waited for before that look may have its number given already, as it may have it on a Unix once its group is
/// empty. The numbers of the system's own programs (the idle process and the system itself) are no group, and this program is never ended. An error says that
/// nobody of the group was there to end, or that the system would end none of them.
#[cfg(windows)]
pub fn kill_hard_group(pgid: Pid) -> io::Result<()> {
    if pgid <= SYSTEM_PROCESSES {
        return Err(no_such_process());
    }
    windows_process::end_group(pgid as u32)
}

/// The numbers up to this one are the system's own on Windows (the idle process is 0 and the system itself is 4), and no group.
#[cfg(windows)]
const SYSTEM_PROCESSES: Pid = 4;

/// The programs of the group `pgid` that the job that holds it has (`guard_group`), as `procinfo::group_members` lists a group on Windows, where a program that was
/// started under the agent stays in the job when the program that started it has ended. A group that nobody holds has no list: what runs under its leader is found
/// by the parents of the programs, as it was.
#[cfg(windows)]
pub fn held_group_members(pgid: Pid) -> Vec<Pid> {
    if pgid <= SYSTEM_PROCESSES {
        return Vec::new();
    }
    windows_process::held_pids(pgid as u32).into_iter().filter_map(|pid| Pid::try_from(pid).ok()).collect()
}

/// Says to every program of the group `pgid` that its terminal is gone (`SIGHUP`), and lets one that was stopped go on to hear it (`SIGCONT`).
#[cfg(unix)]
pub fn hang_up_group(pgid: Pid) -> io::Result<()> {
    if pgid <= 1 { return Err(no_such_process()); }
    let hung = signal_to(-pgid, libc::SIGHUP);
    let went_on = signal_to(-pgid, libc::SIGCONT);
    hung.and(went_on)
}

/// Says to every program of the group `pgid` that the terminal it was started for is gone. Windows has no hang-up to send: the programs of a console hear that
/// it is closed when it is (`ClosePseudoConsole`, which a pane does), and a group that is started with no console of its own to close is told what is told a
/// group that is asked to end (`terminate_group`): Ctrl-Break where it can be sent, and else it is ended. What a program of it does with the word is its own;
/// what a Unix program that hears `SIGHUP` does is to end, which is what happens here to one that does not take Ctrl-Break.
#[cfg(windows)]
pub fn hang_up_group(pgid: Pid) -> io::Result<()> {
    terminate_group(pgid)
}

/// Whether anyone of the group `pgid` is left: signal 0 to the group, which only asks.
#[cfg(unix)]
pub fn is_group_alive(pgid: Pid) -> bool {
    pgid > 1 && signal_to(-pgid, 0).is_ok()
}

/// Whether the group is there: the job that holds it (`guard_group`) has a program left in it, or the program that leads it, or one that runs under it, is there
/// to be ended (`kill_hard_group` says how what runs under a program is found). The number of a program that no longer runs and has none under it is nobody's, as
/// it is on a Unix, and so is the number of one that the system does not let this program end, as a Unix says no for a group that it may not signal.
#[cfg(windows)]
pub fn is_group_alive(pgid: Pid) -> bool {
    pgid > SYSTEM_PROCESSES && windows_process::group_runs(pgid as u32)
}

/// Asks the program that `child` is to end (`SIGTERM`).
#[cfg(unix)]
pub fn terminate_child(child: &mut Child) -> io::Result<()> {
    terminate(child.id() as Pid)
}

/// Lets a program that was started to do one thing, and that nobody asks after, be waited for when it ends: a thread waits for it and goes with it. A `Child` that is only dropped is
/// not waited for, and the program stays in the system's list as a dead entry (a zombie) from the moment it ends until the program that started it does. It ends nothing: a program
/// that does not end holds its thread for as long as it lives.
pub fn leave_to_itself(mut child: Child) {
    let _ = std::thread::Builder::new().name("left to itself".into()).spawn(move || {
        let _ = child.wait();
    });
}

/// There is no asking on Windows that a child can be relied on to take (a child that shares this program's console is told with Ctrl-Break only if it began a group
/// of its own, and one that did not would keep running for the grace that the caller gives): the child is ended at once, which is what `Child::kill` does
/// and the one thing `std` can do there. A caller that holds only a number asks with `terminate`.
#[cfg(windows)]
pub fn terminate_child(child: &mut Child) -> io::Result<()> {
    child.kill()
}

/// Makes the program that `command` starts the leader of a group of its own, so that everything it starts can be ended with it by `terminate_group`
/// and `kill_hard_group`, and a signal meant for this program's group does not reach it. It starts with the signals unblocked (`pty::unblock_signals`): a program
/// inherits the mask of the thread that starts it, and the threads of the system's pool that the window's background work runs on block the signals that end a
/// program, so that one started from them could be ended only by the kill.
#[cfg(unix)]
pub fn own_group(command: &mut Command) -> &mut Command {
    use std::os::unix::process::CommandExt as _;
    // SAFETY: only the signal mask, which is async-signal-safe, is touched between fork and exec.
    unsafe {
        command.pre_exec(|| {
            crate::pty::unblock_signals();
            Ok(())
        });
    }
    command.process_group(0)
}

/// On Windows the program is the root of a new process group (`CREATE_NEW_PROCESS_GROUP`): a console event can then be sent to it alone, where it shares a
/// console with this program. It is in no job when it begins (`Command` puts it in none), so what it starts is not ended when it ends, but by `kill_hard_group`,
/// which is given its number, and a caller that wants all of it to go with this program holds it (`guard_group`), which puts it in a job. It has a console with
/// no window (`CREATE_NO_WINDOW`) too: it is a helper of a program with no console of its own, and a console program that is started from one opens a
/// window on the screen for as long as it lives.
#[cfg(windows)]
pub fn own_group(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt as _;
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
}

/// The flags of `CreateProcess` that `detached` gives: the start of the standalone server with a reduced token (`os_token`) makes the same program as `spawn_detached` does, so it says them
/// by this and not by flags of its own.
#[cfg(windows)]
pub(crate) const DETACHED_FLAGS: u32 = CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS;

/// Makes the program that `command` starts outlive the console and the window that started it: no console at all (`DETACHED_PROCESS`), so that
/// closing the console it was started from does not end it, and a process group of its own, so that a Ctrl+C typed there does not reach it. It is
/// the flags of what the standalone server is started with, by `spawn_detached`.
#[cfg(windows)]
pub fn detached(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt as _;
    command.creation_flags(DETACHED_FLAGS)
}

/// Starts the program of `command` detached (`detached`) and holding nothing of what started this program: what `server::start_daemon` starts the standalone
/// server by, and the one call that starts a program to stay, so that a test starts one by the very call that the product does. A shell that runs a command
/// to read what it says (`x=$(cursio plugin enable ...)`, the tool of an agent) reads until the last holder of its pipe lets go, and the pipe is the
/// standard output of the command, which `Command::spawn` hands on to what it starts with every other inheritable handle: the standard handles of this
/// program are not inheritable while the program starts (`withhold_standard_handles`) and are as they were after, so that the program that stays has
/// the ones that `command` gives it and the command is over when its work is.
#[cfg(windows)]
pub fn spawn_detached(command: &mut Command) -> io::Result<Child> {
    let _withheld = windows_process::withhold_standard_handles();
    detached(command).spawn()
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
/// that it starts opens a window, and none can ask a person on a console. It is in no job when it begins, so what it starts is not ended when it ends, but by
/// `kill_hard_group`, which is given its number, and by the job of `guard_group` where the caller holds it.
#[cfg(windows)]
pub fn lead_session(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt as _;
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
}

/// A small program that holds the group of programs of a command to the one that started it, so that nothing of the group outlives that one: see
/// `guard_group`, and `guard_group_gently` for the group of an agent.
#[cfg(unix)]
pub struct GroupGuard {
    /// The holder: a shell that has joined the group and waits for the line to close. None once `drop` has taken it, to wait for its end.
    holder: Option<Child>,
    /// The write end of the pipe that the holder reads. The system closes it when the program that has it is gone, however it went.
    line: Option<std::process::ChildStdin>,
    /// How the holder ends the group when the line closes with nothing said on it.
    way: Way,
}

/// How a holder ends the group that it holds.
#[cfg(unix)]
enum Way {
    /// At once, by SIGKILL (`guard_group`).
    Now,
    /// By SIGTERM, a second, and SIGKILL (`guard_group_gently`). `noted` is its place in `HOLDERS` and the word that stands there, for as long as it stands.
    Gently { noted: Option<(usize, u64)> },
}

/// What the holder runs (`sh`, whose `read` and `kill` are its own, so that it starts nothing else): it reads one line of its standard input, a pipe
/// that nobody writes to, so it waits until the write end is closed. A line that comes is the word that the holding is over, and it ends by itself; the
/// end of the pipe with no line is the word that the program that held the other end is gone, and it ends the whole group, itself with it (`$1` is
/// the group's number; `kill -s KILL -- "-$1"` is the form that `dash`, `bash` and the `sh` of macOS all take).
#[cfg(unix)]
const HOLDER: &str = "IFS= read -r line && exit 0; kill -s KILL -- \"-$1\" 2>/dev/null; exit 0";

/// What the gentle holder runs: the same word at the end of the pipe, and the same line for the holding being over, but a group whose program is gone is
/// asked to end first (SIGTERM), given a second, and only then killed (`sleep` is the one program that it starts, after the pipe has ended and not before).
/// It ignores SIGTERM itself from the start, for it is a member of the group and must be there to send the kill when the request does not end the group.
#[cfg(unix)]
const GENTLE_HOLDER: &str =
    "trap '' TERM; IFS= read -r line && exit 0; kill -s TERM -- \"-$1\" 2>/dev/null; sleep 1; kill -s KILL -- \"-$1\" 2>/dev/null; exit 0";

/// What the holder is called by (`$0` of its script): the one word that tells a holder from a program of the agent's, for the places that look at what runs in a
/// group (`is_holder`).
#[cfg(unix)]
const HOLDER_NAME: &str = "cursio-holder";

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

/// The holders of the groups that gentle guards hold, for the handler of a signal (`stand_down_from_signal`): the group's number in the upper half of a word
/// and the holder's in the lower (a number is 32 bits), and 0 for a place that is free. One word is read with one load, so a handler never meets the
/// halves of two, and it takes no lock, which a handler may not.
#[cfg(unix)]
static HOLDERS: [std::sync::atomic::AtomicU64; 8] = [const { std::sync::atomic::AtomicU64::new(0) }; 8];

/// Starts the holder of the group `pgid` that runs `script`, as a member of that group, and gives it and the write end of the pipe that it reads. It is an
/// error where there is no group to join (its leader is gone and nobody else is in it) or the holder could not start. The one place that starts a holder.
#[cfg(unix)]
fn start_holder(pgid: Pid, script: &str) -> io::Result<(Child, Option<std::process::ChildStdin>)> {
    use std::os::unix::process::CommandExt as _;
    if pgid <= 1 { return Err(no_such_process()); }
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", script, HOLDER_NAME, &pgid.to_string()])
        .env_clear()
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(pgid);
    let mut holder = command.spawn()?;
    let line = holder.stdin.take();
    Ok((holder, line))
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
    let (holder, line) = start_holder(pgid, HOLDER)?;
    Ok(GroupGuard { holder: Some(holder), line, way: Way::Now })
}

/// Holds the group of an agent's adapter to this program as `guard_group` holds a command's, with a holder that is GENTLE: when this program is gone it asks the
/// group to end (SIGTERM), waits a second, and only then kills what is left. The holder of `guard_group` kills at once, which is right for a command and wrong
/// for an adapter that needs time to end politely, which it cuts in the middle of its end. The study measured it (research117, b2410) on an adapter that does
/// not end by the request, where four programs were left and none was after 1.02 s, and on one that needs half a second to end, which finished, where the holder
/// that kills at once emptied the group in 52 ms and cut that end.
///
/// The holder is a member of the group, so it ignores SIGTERM for as long as this program lives: it has to be there to send the kill, and the request that this
/// program makes to the group when it ends the agent itself is not meant for it. What follows is that a group with its holder in it is never found empty, and a
/// holder that was not told the holding is over asks the group again, so a caller that ends the group by itself lets go of the holder BEFORE it asks after the
/// group or signals it (`GroupGuard::stand_down`; `SharedGuard`; a handler of a signal has `stand_down_from_signal`). Where the caller lets go of the guard at
/// the end of a group that is given time (`Agent::retire`), the holder is kept for that time, and is let go of when it is over.
///
/// The cost is one `/bin/sh` of about 2.1 MiB for each adapter, for as long as its group is held. It is not a program that the agent started: `is_holder`
/// tells it. Windows holds the group by a job and has no such holder (see the function of that system below).
#[cfg(unix)]
pub fn guard_group_gently(pgid: Pid) -> io::Result<GroupGuard> {
    let (holder, line) = start_holder(pgid, GENTLE_HOLDER)?;
    let noted = note_holder(pgid, holder.id());
    Ok(GroupGuard { holder: Some(holder), line, way: Way::Gently { noted } })
}

/// Holds the group of an agent's adapter to this program on Windows as a command's group is held (`guard_group`): by the job that has the adapter and everything that it
/// starts, which the system ends when this program is gone, however it went, so that a `cursio acp` that is killed outright (`TerminateProcess`, which nothing of it answers)
/// leaves nothing of its agent running (b2484). A job has nobody to ask, so there is no second here for an adapter that needs time to end by itself, as a Unix holder gives:
/// the group ends at once when this program is killed. When this program ends the group itself (`Agent::retire`, `terminate_group`) it is ended as it is on any group that is
/// held, and a guard that is let go of (`GroupGuard::stand_down`) leaves the group as it was, as on a Unix. It is an error where the group cannot be held (its leader is gone,
/// or the system would not put it in a job): the caller goes on without a guard, as it does where a Unix holder could not start.
#[cfg(windows)]
pub fn guard_group_gently(pgid: Pid) -> io::Result<GroupGuard> {
    guard_group(pgid)
}

/// Puts the holder `holder` of the group `pgid` in the first free place of `HOLDERS`, and says which place and what stands there: none when all are taken, and a
/// handler of a signal then does without it.
#[cfg(unix)]
fn note_holder(pgid: Pid, holder: u32) -> Option<(usize, u64)> {
    use std::sync::atomic::Ordering;
    let word = (u64::from(pgid as u32) << 32) | u64::from(holder);
    HOLDERS.iter().position(|place| place.compare_exchange(0, word, Ordering::AcqRel, Ordering::Acquire).is_ok()).map(|at| (at, word))
}

/// The monotonic clock in nanoseconds, for a place that waits by the clock in the handler of a signal, where nothing may lock or allocate: `clock_gettime(2)` is
/// async-signal-safe. A wait that counts its sleeps ends later than it says where the machine is busy or the timers of a program at a low priority are coalesced
/// (a sleep of 10 ms that takes 30 is no rarity there), and a handler that gives a second to what it asked to end (`acp::cli::ended_by`) must not give two.
#[cfg(unix)]
pub fn monotonic_nanos() -> u64 {
    let mut at = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `at` is a timespec that the call fills in, and nothing else is read or written; `clock_gettime` is async-signal-safe.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut at) };
    (at.tv_sec.max(0) as u64).saturating_mul(1_000_000_000).saturating_add(at.tv_nsec.max(0) as u64)
}

/// Waits until `ended` says yes, or until `within` nanoseconds have gone by on the clock `now`, and says whether it ended: it asks, sleeps with `sleep`, and asks again. The
/// time is the clock's and not a count of sleeps: a sleep takes longer than it was asked for where the machine is busy or the timers of a low priority are coalesced, and a
/// hundred sleeps of 10 ms took more than the two seconds that the server gives a program to end before it kills it (b4065). `looks` is the most that is asked, for a clock
/// that stands still, and nothing else. It locks and allocates nothing itself, so a handler of a signal can keep its time with it, by the calls that are safe there.
#[cfg(any(unix, test))]
pub fn wait_by_the_clock(within: u64, looks: usize, mut now: impl FnMut() -> u64, mut ended: impl FnMut() -> bool, mut sleep: impl FnMut()) -> bool {
    let until = now().saturating_add(within);
    for _ in 0..looks {
        if ended() {
            return true;
        }
        if now() >= until {
            return false;
        }
        sleep();
    }
    false
}

/// What the handler of a signal does about the holder of the group `pgid` before it asks the group to end (`acp::cli::ended_by`): the holder is killed and
/// waited for, a few milliseconds, so that the group is not found alive by it for the second that a holder lives on, nor asked a second time. It is the same
/// as `GroupGuard::stand_down` for a place that may not lock, allocate or wait for long: the loads, `kill(2)`, `waitpid(2)` and `nanosleep(2)` below are all
/// async-signal-safe. Nothing is done for a group that has no holder noted (a guard that was let go of, or one that was never made).
#[cfg(unix)]
pub fn stand_down_from_signal(pgid: Pid) {
    use std::sync::atomic::Ordering;
    for place in &HOLDERS {
        let word = place.load(Ordering::Acquire);
        if word == 0 || (word >> 32) as u32 != pgid as u32 {
            continue;
        }
        // Taken out first: the guard that was dropped meanwhile finds it gone, and its holder is not signalled by a number that was given out again.
        if place.compare_exchange(word, 0, Ordering::AcqRel, Ordering::Acquire).is_err() {
            continue;
        }
        let holder = (word & 0xFFFF_FFFF) as libc::pid_t;
        // SAFETY: kill, waitpid and nanosleep are async-signal-safe, and `status` is ours. The holder is this program's child, so its number is not given out
        // again before it is waited for, and the place was taken out of the table before this.
        unsafe {
            libc::kill(holder, libc::SIGKILL);
            let tick = libc::timespec { tv_sec: 0, tv_nsec: 2_000_000 };
            for _ in 0..50 {
                let mut status = 0;
                if libc::waitpid(holder, &mut status, libc::WNOHANG) != 0 {
                    break;
                }
                libc::nanosleep(&tick, std::ptr::null_mut());
            }
        }
    }
}

/// Whether `args` are the words of a holder that `guard_group` or `guard_group_gently` started (what a listing of the programs of a group says of one): it is
/// not a program that the agent started, and a place that lists what the agent left running does not list it.
#[cfg(unix)]
pub fn is_holder(args: &[String]) -> bool {
    matches!(args, [shell, flag, _script, name, _group] if shell == "/bin/sh" && flag == "-c" && name == HOLDER_NAME)
}

/// A holder is a program of Unix: a group on Windows is held by a job, which is in no listing of programs.
#[cfg(windows)]
pub fn is_holder(args: &[String]) -> bool {
    let _ = args;
    false
}

#[cfg(unix)]
impl GroupGuard {
    /// Lets go of the group: the holder is told that the holding is over and ends by itself, and what is left of the group is as it was. For a command
    /// whose leader has ended: what it left running is no longer held to anything.
    pub fn stand_down(mut self) {
        self.unnote();
        if let Some(mut line) = self.line.take() {
            use std::io::Write as _;
            let _ = line.write_all(b"\n");
        }
        if let Some(holder) = self.holder.as_mut() {
            wait_a_little(holder, HOLDER_WAIT);
        }
    }

    /// Takes the holder's place out of `HOLDERS`, where it stands: before the holder is waited for, for its number is the system's to give out again after that.
    fn unnote(&mut self) {
        use std::sync::atomic::Ordering;
        if let Way::Gently { noted } = &mut self.way
            && let Some((at, word)) = noted.take()
        {
            let _ = HOLDERS[at].compare_exchange(word, 0, Ordering::AcqRel, Ordering::Acquire);
        }
    }
}

#[cfg(unix)]
impl Drop for GroupGuard {
    /// Closing the line with nothing said on it is what tells the holder to end the group: a guard that is dropped while its group runs ends it. The holder that
    /// ends it at once is waited for here; the gentle one takes a second, which a program that drops a guard (a thread that is over, a function that returns) does
    /// not wait for, and a thread of its own takes the holder's end so that none is left behind as a zombie.
    fn drop(&mut self) {
        self.unnote();
        let armed = self.line.take().is_some();
        let Some(mut holder) = self.holder.take() else { return };
        match self.way {
            Way::Now => wait_a_little(&mut holder, HOLDER_WAIT),
            Way::Gently { .. } if armed => {
                let _ = std::thread::Builder::new().name("holder-wait".into()).spawn(move || {
                    let _ = holder.wait();
                });
            }
            Way::Gently { .. } => wait_a_little(&mut holder, HOLDER_WAIT),
        }
    }
}

/// What holds a group to the program that started it on Windows: the job that has the programs of the group (`guard_group`). The system ends every program of
/// a job when its last handle is closed, which this program's is when it is gone, however it went (an end by `TerminateProcess` included, which no code of this
/// program can answer). There is no holder to start, as there is on a Unix: the job is the holder.
#[cfg(windows)]
pub struct GroupGuard {
    /// The number of the program that leads the group, which is how the group is found for `kill_hard_group` and `is_group_alive`.
    leader: u32,
    /// The job. None once the guard has stood down, or has ended the group.
    job: Option<std::sync::Arc<windows_process::Job>>,
}

/// Holds the group `pgid` to this program, so that its programs do not outlive it whatever happens to it: one job has the leader and every program that runs
/// under it now, and everything that any of them starts from then on joins it by itself, so a command that starts a build that starts a server has all three
/// held. The same job is what ends the group by its number (`terminate_group` when no console event can be sent, `kill_hard_group`), at once and with what a
/// program of it started a moment ago. It is an error where there is no group to hold (the leader is gone and nobody else is in it, or the number is no
/// program's), or what the system said of the one that it would not hold: the caller goes on without one, as it does on a Unix.
#[cfg(windows)]
pub fn guard_group(pgid: Pid) -> io::Result<GroupGuard> {
    if pgid <= SYSTEM_PROCESSES {
        return Err(no_such_process());
    }
    let leader = pgid as u32;
    let job = windows_process::hold(leader)?;
    Ok(GroupGuard { leader, job: Some(job) })
}

#[cfg(windows)]
impl GroupGuard {
    /// Lets go of the group: the job is told not to end what is in it when it is closed, and is closed, and what is left of the group is as it was. For a
    /// command whose leader has ended: what it left running is no longer held to anything.
    pub fn stand_down(mut self) {
        if let Some(job) = self.job.take() {
            windows_process::let_go(self.leader, &job);
        }
    }
}

#[cfg(windows)]
impl Drop for GroupGuard {
    /// A guard that is dropped while its group runs ends it: every program of the job is ended, as closing the job would do.
    fn drop(&mut self) {
        if let Some(job) = self.job.take() {
            windows_process::release(self.leader, &job);
        }
    }
}

/// A guard that more than one place may let go of, the first to do so doing it: the thread that writes to an agent lets go of the holder of its group when that
/// writing is over, what ends the agent by itself finds none left, and `take` moves it elsewhere, so that neither does. It holds none where no guard could be
/// made (a holder that did not start, a group that could not be held).
#[derive(Clone, Default)]
pub struct SharedGuard(std::sync::Arc<std::sync::Mutex<Option<GroupGuard>>>);

impl SharedGuard {
    pub fn new(guard: Option<GroupGuard>) -> SharedGuard {
        SharedGuard(std::sync::Arc::new(std::sync::Mutex::new(guard)))
    }

    /// Takes the guard out, to be let go of by whoever takes it, or kept for as long as that one wants. None where it is gone already.
    pub fn take(&self) -> Option<GroupGuard> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take()
    }

    /// Lets go of the group (`GroupGuard::stand_down`), if nobody has. Nothing is held while that is waited for.
    pub fn stand_down(&self) {
        if let Some(guard) = self.take() {
            guard.stand_down();
        }
    }

    /// What lets go of the group when it is dropped, however the place that has it comes to its end: a thread that returns by any of its ways, a function that
    /// is left early. A drop guard, so that no way out of the place leaves the holder armed.
    pub fn let_go_at_end(&self) -> LetGo {
        LetGo(self.clone())
    }
}

/// See `SharedGuard::let_go_at_end`.
pub struct LetGo(SharedGuard);

impl Drop for LetGo {
    fn drop(&mut self) {
        self.0.stand_down();
    }
}

/// What a call keeps of the group of a program that it started with `lead_session`, from the start of the program to its end, so that a call that gives up
/// on the program (`kill_hard_group`) ends everything that the program started. A Unix has nothing to keep: a signal to the group reaches every program in it
/// whatever became of the program that started it, and no holder is started (`guard_group` starts one, for a call that lasts a few milliseconds).
#[cfg(unix)]
pub struct Followed;

/// What a call keeps of the group of a program that it started with `lead_session`, from the start of the program to its end, so that a call that gives up
/// on the program (`kill_hard_group`) ends everything that the program started. Windows has no group to signal: `kill_hard_group` ends what runs under the
/// leader by the parent that each program has, and a shell that git runs a hook in is a Unix shell that `fork`s and `exec`s, whose first process ends and
/// leaves the program that it became with a parent that is not there, so a walk of the parents never reaches it. A job that has the leader from its start
/// has every program that the leader begins, wherever its parent went. It holds nothing where the hold could not be made (the program was over already,
/// or the system said no), and the call goes on as it did before.
#[cfg(windows)]
pub struct Followed(Option<GroupGuard>);

/// Keeps nothing of the group that `pgid` leads: `kill_hard_group` reaches every program of it by the group.
#[cfg(unix)]
pub fn follow_group(pgid: Pid) -> Followed {
    let _ = pgid;
    Followed
}

/// Keeps the group that `pgid` leads, which was started a moment ago, in a job until the call is over (`Followed::stand_down`) or gives up on it
/// (`kill_hard_group`; a `Followed` that is dropped while the group runs ends it too, as a `GroupGuard` does).
#[cfg(windows)]
pub fn follow_group(pgid: Pid) -> Followed {
    Followed(guard_group(pgid).ok())
}

impl Followed {
    /// The call is over: what the program left running (a `git gc` that went on in the background, a server that a hook meant to start) runs on, as it
    /// does on a Unix, and nothing ends it with the call any more.
    pub fn stand_down(self) {
        #[cfg(windows)]
        if let Some(guard) = self.0 {
            guard.stand_down();
        }
    }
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

#[cfg(test)]
mod wait_tests;

// What a program that is started and left to itself leaves of itself when it ends (`leave_to_itself`).
#[cfg(all(test, unix))]
mod leave_to_itself_tests;
// The signals that a program in a group of its own hears (`own_group`).
#[cfg(all(test, unix))]
mod mask_tests;
// What a helper that gives up at its deadline leaves of the programs that its program started.
#[cfg(all(test, unix))]
mod ends_at_deadline_tests;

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
        // A shell that a busy machine starts late forks its program as the signals arrive, and a program that is born after them is of the group and was asked nothing: while anyone of the group is
        // there it is ended hard again (never once the group is empty, whose number may be another group's by then), so the test waits for the group to be gone and not for one kill to have reached all.
        assert!(
            within(crate::testkit::slack_for(Duration::from_secs(10)), || {
                if !is_group_alive(group) {
                    return true;
                }
                let _ = kill_hard_group(group);
                false
            }),
            "nobody of the group is left"
        );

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

    /// A small tree under a shell, as a person's long command makes one: the shell (it leads a group of its own, as `own_group` makes it), a shell that it
    /// started, and `ping` under that, which runs for half a minute and says nothing. It is ended when this is dropped, so a test that fails leaves nothing.
    struct Tree {
        shell: Child,
    }

    impl Tree {
        /// A shell that runs `line`, with this for its standard input.
        fn of(line: &str, stdin: Stdio) -> Tree {
            let mut command = Command::new("cmd.exe");
            command.args(["/d", "/c", line]).stdin(stdin).stdout(Stdio::null()).stderr(Stdio::null());
            Tree { shell: own_group(&mut command).spawn().expect("cmd starts") }
        }

        /// The shell, the shell under it and `ping` under that, once all three are there and have been for a while. A console program that is still starting
        /// when the program that started it is ended ends itself a few milliseconds after (a program that has run for 30 ms does not), so what a test ends
        /// one of and expects the others to go on is given the time that it takes to start, which a loaded machine makes long.
        fn standard() -> (Tree, [Pid; 3]) {
            let tree = Tree::of("cmd /d /c ping -n 30 127.0.0.1 > nul", Stdio::null());
            let numbers = [tree.shell.id() as Pid, tree.wait_for("cmd", &[]), tree.wait_for("ping", &[])];
            std::thread::sleep(crate::testkit::slack_for(Duration::from_millis(400)));
            (tree, numbers)
        }

        /// A program of this name that runs under the shell and is none of `but`, once there is one.
        fn wait_for(&self, name: &str, but: &[Pid]) -> Pid {
            wait_under(self.shell.id(), name, but)
        }
    }

    /// A program of this name that runs under the program `leader` and is none of `but`, once there is one.
    fn wait_under(leader: u32, name: &str, but: &[Pid]) -> Pid {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        loop {
            let found = crate::procinfo::descendants(leader)
                .into_iter()
                .map(|(pid, _)| pid as Pid)
                .find(|pid| !but.contains(pid) && crate::procinfo::comm_of(*pid).as_deref() == Some(name));
            if let Some(found) = found {
                return found;
            }
            assert!(Instant::now() < until, "no {name} runs under {leader}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Ends the group of the number that it is given by that number when it is dropped, whatever the test that has it came to.
    struct EndsGroup(Pid);

    impl Drop for EndsGroup {
        fn drop(&mut self) {
            let _ = kill_hard_group(self.0);
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = kill_hard_group(self.shell.id() as Pid);
            let _ = self.shell.kill();
            let _ = self.shell.wait();
        }
    }

    fn all_gone(numbers: &[Pid]) {
        for number in numbers {
            assert!(gone_within(*number, Duration::from_secs(5)), "{number} was not ended");
        }
    }

    #[test]
    fn a_program_is_ended_by_its_number_with_no_asking_and_what_is_not_there_or_not_ours_is_told_as_a_unix_tells_it() {
        let mut command = Command::new("cmd");
        command.args(["/C", "ping -n 30 127.0.0.1 > NUL"]);
        let mut child = own_group(&mut command).spawn().expect("cmd starts");
        let pid = child.id() as Pid;
        assert_eq!(seen(pid), Some(true));

        kill_hard(pid).expect("a program that runs is ended by its number");

        assert_eq!(child.wait().unwrap().code(), Some(1), "it was ended, and did not end by itself: with the code that Child::kill gives");
        // Its number is held open here, so the system still has it and says that it has ended: it is not there to end.
        for result in [kill_hard(pid), terminate(pid)] {
            let error = result.unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::NotFound, "{error}");
            assert_eq!(crate::io_words::why(&error), "it is not there");
        }
        // A number that no program has, and numbers that are no program's.
        for number in [0, -1, -4242, NOBODY] {
            for result in [kill_hard(number), terminate(number)] {
                assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound, "{number}");
            }
        }
        // A program that this one may not end: the system itself, which nobody can end, and this program, which no caller by number means to end.
        for number in [SYSTEM_PROCESSES, std::process::id() as Pid] {
            for result in [kill_hard(number), terminate(number)] {
                let error = result.unwrap_err();
                assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{number}: {error}");
                assert_eq!(crate::io_words::why(&error), "permission was denied", "the words of a Unix for the same");
            }
        }
        assert!(exists(std::process::id() as Pid), "and this program was not ended");
    }

    #[test]
    fn a_program_that_shares_no_console_with_this_one_is_ended_at_once_when_it_is_asked_to_end() {
        let mut command = Command::new("cmd");
        command.args(["/C", "ping -n 30 127.0.0.1 > NUL"]);
        let mut child = own_group(&mut command).spawn().expect("cmd starts");
        let pid = child.id() as Pid;
        assert!(!windows_process::shares_console(pid as u32), "a program that own_group starts has a console of its own");

        terminate(pid).expect("it is asked");

        assert_eq!(child.wait().unwrap().code(), Some(1), "no console event can reach it, and what is asked of it is done");
    }

    /// The name of a test of this module as `--exact` takes it (the path from the crate's root), for the tests that run the test program again.
    fn path_of(test: &str) -> String {
        let here = module_path!();
        format!("{}::{test}", here.split_once("::").map_or(here, |(_, path)| path))
    }

    /// Ctrl-Break is the one polite word of Windows: a program that began a group of its own and shares the console of the one that asks hears it, and a program
    /// that does nothing about it ends (with `STATUS_CONTROL_C_EXIT`). A program that has no console cannot send it, and the test program may have none (a
    /// harness that runs it with pipes gives it none), so the test makes the console: it runs the test program again with a console of its own that has no window
    /// (`own_group` gives one), and that program is the one that asks (`the_asker_with_a_console_that_the_test_that_starts_it_looks_at`).
    #[test]
    fn a_program_that_began_a_group_of_its_own_on_the_console_of_the_one_that_asks_is_sent_ctrl_break_and_is_not_ended_at_once() {
        let mut command = Command::new(std::env::current_exe().expect("the test program is there"));
        command
            .args(["--exact", &path_of("the_asker_with_a_console_that_the_test_that_starts_it_looks_at"), "--nocapture", "--test-threads=1"])
            .env("CURSIO_TEST_ASKS_BY_CTRL_BREAK", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let asker = own_group(&mut command).spawn().expect("the test program starts");

        let done = asker.wait_with_output().expect("the asker ends");

        let (said, failed) = (String::from_utf8_lossy(&done.stdout).into_owned(), String::from_utf8_lossy(&done.stderr).into_owned());
        assert!(done.status.success(), "the asker failed:\n{said}\n{failed}");
        assert!(said.contains("ctrl-break checked"), "the asker did not get as far as the check:\n{said}\n{failed}");
    }

    /// Not a test of its own: where the test program is run by the test above (the variable is set) it has a console, starts a program in a group of its own
    /// that shares it, asks it to end, and looks at how it ended. Everywhere else it has nothing to do. `findstr` with a standard input that nobody writes to
    /// waits for ever and does nothing about a console event.
    #[test]
    fn the_asker_with_a_console_that_the_test_that_starts_it_looks_at() {
        use std::os::windows::process::CommandExt as _;
        if std::env::var_os("CURSIO_TEST_ASKS_BY_CTRL_BREAK").is_none() {
            return;
        }
        assert!(windows_process::shares_console(std::process::id()), "the asker was started with a console of its own");
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        for by_group in [false, true] {
            let mut command = Command::new(format!(r"{system}\System32\findstr.exe"));
            command.arg("^").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NEW_PROCESS_GROUP);
            let mut child = command.spawn().expect("findstr starts");
            let pid = child.id() as Pid;
            // A program joins the console a moment after it has started, and Ctrl-Break is sent to what has joined.
            let joined_by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
            while !windows_process::shares_console(pid as u32) {
                assert!(
                    Instant::now() < joined_by,
                    "a program that is started with no console of its own shares the one of the program that started it"
                );
                std::thread::sleep(Duration::from_millis(5));
            }

            let asked = if by_group { terminate_group(pid) } else { terminate(pid) };
            asked.expect("Ctrl-Break is sent");

            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
            let status = loop {
                match child.try_wait().unwrap() {
                    Some(status) => break status,
                    None if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
                    None => {
                        let _ = child.kill();
                        let _ = child.wait();
                        panic!("findstr did not end when it was sent Ctrl-Break (by_group {by_group})");
                    }
                }
            };
            assert_eq!(status.code(), Some(0xC000_013A_u32 as i32), "ended by the console event (STATUS_CONTROL_C_EXIT), and not by TerminateProcess, whose code is 1 (by_group {by_group})");
        }
        println!("ctrl-break checked");
    }

    #[test]
    fn each_program_of_a_tree_is_ended_by_its_own_number_and_ending_one_leaves_the_others() {
        let (_tree, [shell, inner, ping]) = Tree::standard();

        kill_hard(shell).expect("the shell is ended");

        all_gone(&[shell]);
        assert_eq!((seen(inner), seen(ping)), (Some(true), Some(true)), "ending one program ends one program: what it started goes on");
        kill_hard(inner).expect("the shell under it is ended");
        all_gone(&[inner]);
        assert_eq!(seen(ping), Some(true));
        kill_hard(ping).expect("and ping");
        all_gone(&[shell, inner, ping]);
    }

    #[test]
    fn a_number_that_another_program_has_than_the_one_that_was_listed_under_it_is_not_ended() {
        let mut command = Command::new("cmd");
        command.args(["/C", "ping -n 30 127.0.0.1 > NUL"]);
        let mut child = own_group(&mut command).spawn().expect("cmd starts");
        let pid = child.id();
        let began = windows_process::began(pid).expect("a program that runs says when it began");

        assert_eq!(windows_process::end_one_that_began(pid, began + 1), Some(false), "a program that began at another moment has the number now");
        assert_eq!(windows_process::end_one_that_began(pid, began.saturating_sub(1)), Some(false));
        assert_eq!(seen(pid as Pid), Some(true), "and it was not ended");

        assert_eq!(windows_process::end_one_that_began(pid, began), Some(true), "the one that was listed is ended");
        assert_eq!(child.wait().unwrap().code(), Some(1));
    }

    #[test]
    fn a_leader_that_was_looked_at_keeps_its_number_after_it_is_waited_for_and_what_it_left_is_ended_by_that_number() {
        // A thread waits for an agent's program and is done with it the moment it has ended, so that nothing holds its number but the look at its group.
        let mut command = Command::new("cmd.exe");
        command.args(["/d", "/c", "cmd /d /c ping -n 30 127.0.0.1 > nul"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut leader = own_group(&mut command).spawn().expect("cmd starts");
        let pid = leader.id() as Pid;
        let _ends = EndsGroup(pid);
        let numbers = [wait_under(pid as u32, "cmd", &[]), wait_under(pid as u32, "ping", &[])];
        std::thread::sleep(crate::testkit::slack_for(Duration::from_millis(400)));
        assert!(!windows_process::leader_is_held(pid as u32), "nothing was asked after the group");

        assert!(is_group_alive(pid), "the group runs");
        assert!(windows_process::leader_is_held(pid as u32), "the first look at a group holds the number of its leader");

        kill_hard(pid).expect("the leader is ended on its own");
        leader.wait().unwrap();
        drop(leader);
        std::thread::sleep(Duration::from_millis(100));

        assert!(windows_process::began(pid as u32).is_some(), "the number is not given to another program: it is the leader's still, and it has ended");
        assert_eq!(seen(pid), Some(false));
        assert_eq!((seen(numbers[0]), seen(numbers[1])), (Some(true), Some(true)), "what the leader started goes on");
        assert!(is_group_alive(pid), "and it is found by the number of the leader that has gone");
        kill_hard_group(pid).expect("and is ended by it");
        all_gone(&numbers);
        assert!(!is_group_alive(pid));
    }

    #[test]
    fn a_tree_that_nobody_holds_is_ended_by_the_number_of_its_group_and_every_number_is_gone() {
        let (tree, numbers) = Tree::standard();
        assert!(is_group_alive(numbers[0]));

        kill_hard_group(numbers[0]).expect("a group that is there is ended");

        all_gone(&numbers);
        assert!(!is_group_alive(numbers[0]));
        assert_eq!(kill_hard_group(numbers[0]).unwrap_err().kind(), io::ErrorKind::NotFound, "nobody is left to end");
        drop(tree);
    }

    #[test]
    fn a_group_that_is_held_is_ended_whole_by_its_job_with_every_program_in_it() {
        let (tree, numbers) = Tree::standard();
        let group = numbers[0];
        let guard = guard_group(group).expect("a group that is there is held");
        assert!(is_group_alive(group));
        for number in numbers {
            assert!(windows_process::holds(group as u32, number as u32), "{number} is held by the job, with what was running when it was made");
        }

        kill_hard_group(group).expect("a group that is held is ended");

        all_gone(&numbers);
        assert!(!is_group_alive(group), "nobody of the group is left");
        drop(guard);
        drop(tree);
    }

    #[test]
    fn a_group_that_is_asked_to_end_or_hung_up_with_no_console_event_to_send_is_ended_at_once_held_or_not() {
        type Ask = fn(Pid) -> io::Result<()>;
        let asks: [(&str, Ask); 2] = [("terminate_group", terminate_group), ("hang_up_group", hang_up_group)];
        for (name, ask) in asks {
            for held in [true, false] {
                let (tree, numbers) = Tree::standard();
                let guard = held.then(|| guard_group(numbers[0]).expect("a group that is there is held"));

                ask(numbers[0]).unwrap_or_else(|error| panic!("{name} (held {held}): {error}"));

                all_gone(&numbers);
                assert!(!is_group_alive(numbers[0]), "{name} (held {held})");
                drop(guard);
                drop(tree);
            }
        }
    }

    #[test]
    fn a_guard_that_is_dropped_ends_its_group_and_one_that_stands_down_leaves_it_as_it_was() {
        let (tree, numbers) = Tree::standard();
        drop(guard_group(numbers[0]).expect("a group that is there is held"));
        all_gone(&numbers);
        assert!(!is_group_alive(numbers[0]));
        drop(tree);

        let (tree, numbers) = Tree::standard();
        guard_group(numbers[0]).expect("a group that is there is held").stand_down();
        assert!(numbers.iter().all(|number| seen(*number) == Some(true)), "what was held goes on once it is let go of");
        assert!(is_group_alive(numbers[0]));
        kill_hard_group(numbers[0]).expect("a group that is let go of is ended like any group that nobody holds");
        all_gone(&numbers);
        drop(tree);
    }

    #[test]
    fn a_program_that_a_held_group_starts_later_joins_its_job_by_itself() {
        // The shell waits for a line before it starts `ping`, so that `ping` begins after the group is held.
        let mut tree = Tree::of("set /p line=& ping -n 30 127.0.0.1 > nul", Stdio::piped());
        let group = tree.shell.id() as Pid;
        let guard = guard_group(group).expect("a group that is there is held");
        let mut line = tree.shell.stdin.take().expect("the shell reads from a pipe");
        std::io::Write::write_all(&mut line, b"go\r\n").expect("the shell is told to go on");
        drop(line);

        let ping = tree.wait_for("ping", &[]);

        assert!(windows_process::holds(group as u32, ping as u32), "a program that began after the group was held is in its job");
        kill_hard_group(group).expect("the group is ended");
        all_gone(&[group, ping]);
        drop(guard);
    }

    /// Not a test of its own: where the test program is run by `a_group_that_is_held_goes_with_the_program_that_holds_it_even_when_that_one_is_ended_outright`
    /// (the variable is set) it holds the group that it is given, says so, and waits to be ended. Everywhere else it has nothing to do.
    #[test]
    fn a_holder_of_a_group_that_the_test_that_starts_it_ends() {
        let Some(group) = std::env::var("CURSIO_TEST_HOLD_GROUP").ok().and_then(|text| text.parse::<Pid>().ok()) else {
            return;
        };
        let guard = guard_group(group).expect("the group is there to be held");
        println!("held");
        // Its end is the test's to give: not a drop of the guard, which ends the group itself, and is not what is looked at.
        std::mem::forget(guard);
        std::thread::sleep(Duration::from_secs(60));
    }

    #[test]
    fn a_group_that_is_held_goes_with_the_program_that_holds_it_even_when_that_one_is_ended_outright() {
        use std::io::BufRead as _;
        let (tree, numbers) = Tree::standard();
        let mut holder = Command::new(std::env::current_exe().expect("the test program is there"))
            .args(["--exact", &path_of("a_holder_of_a_group_that_the_test_that_starts_it_ends"), "--nocapture", "--test-threads=1"])
            .env("CURSIO_TEST_HOLD_GROUP", numbers[0].to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the test program starts");
        // The harness writes `test <name> ... ` and the holder's word follows it on the same line.
        let said = std::io::BufReader::new(holder.stdout.take().unwrap()).lines().map_while(Result::ok).any(|line| line.trim_end().ends_with(" held"));
        if !said {
            let _ = holder.kill();
            let _ = holder.wait();
            panic!("the holder did not hold the group");
        }
        assert!(numbers.iter().all(|number| seen(*number) == Some(true)), "the group runs while its holder does");

        holder.kill().expect("the holder is ended outright: nothing of its own can answer that");
        let _ = holder.wait();

        all_gone(&numbers);
        drop(tree);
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
        for number in [-5, 0, 1, 4, NOBODY] {
            for result in [kill_hard_group(number), terminate_group(number), hang_up_group(number)] {
                assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound, "{number}");
            }
            assert!(guard_group(number).is_err(), "{number} is no group to hold");
            assert!(!is_group_alive(number), "{number}");
        }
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
