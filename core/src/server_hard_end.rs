//! The end of the server, made so that nothing in it can hold the server for ever. A person pressed `End all panes and restart server` and found the old server still there
//! minutes after, with its programs running, so that the next window met it again. What is bounded here:
//! - the programs of the panes are told in three words, each with a time to be heard (`end_programs`): the hang-up, the request to end, the kill. What turns the first two away is ended by the third;
//! - what the server writes before it hangs the programs up has a time of its own (`within`), and is let go on behind when the time is over;
//! - a pane's lock is never waited for while a program is looked at (`program_is_over`): a thread that held it for good would hold the end of the server with it;
//! - a standalone server is gone `SHUTDOWN_CEILING` after it was asked, whatever has stalled, with what it started (`Ceiling`, `end_this_process`);
//! - a second ask while the first is at it waits for the first and never ends the process while the first still has programs to end (`take_the_end`).

use super::*;

/// The three words that a server says to a program it ends, in the order it says them (`end_programs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Word {
    HangUp,
    Terminate,
    Kill,
}

/// How long each word has to be heard before the next is said. The hang-up has as long as a closed pane's program is given (`PROGRAMS_END_WITHIN`: the program that holds a Thread needs
/// about a second after it to end what its agent started); the request to end and the kill have a short time each, for a program that ends at them is not waited for beyond its end.
pub(super) const GRACES: [Duration; 3] = [PROGRAMS_END_WITHIN, Duration::from_secs(1), Duration::from_millis(500)];

/// How long what the server writes before it hangs its programs up (the helpers, the workflow runs, the scrollback) may take. Past it the programs are ended all the same, and the writing goes on behind them.
pub(super) const SAVE_WITHIN: Duration = Duration::from_secs(2);

/// How long the look at what each Thread's agent started in groups of its own may take. It is read before the hang-up, while the agent is there to be read.
pub(super) const LOOK_WITHIN: Duration = Duration::from_secs(1);

/// How long a standalone server that was asked to end may take in all, whatever has stalled: the three words take at most 3.5 seconds, the two bounded waits above the rest of what is under it, and what is left is for a look that cannot be made.
pub(super) const SHUTDOWN_CEILING: Duration = Duration::from_secs(8);

/// What a server is at, as an ask to end finds it (`Server::ending`).
pub(super) const NOT_ENDING: u8 = 0;
pub(super) const ENDING: u8 = 1;
pub(super) const ENDED: u8 = 2;

/// Ends `programs` in three words. `say` gives each that is still there the hang-up, and the programs have the first of `graces` to be over (`over`); what is left is asked to end, and has the second; what is left
/// after that is killed, and has the third. A program that is over at a word is not said the next, and the wait ends as soon as every one is over. Returns how many are still there at the end.
pub(super) fn end_programs<P>(programs: &[P], say: impl Fn(&P, Word), over: impl Fn(&P) -> bool, graces: [Duration; 3]) -> usize {
    let mut left: Vec<&P> = programs.iter().collect();
    for (word, grace) in [Word::HangUp, Word::Terminate, Word::Kill].into_iter().zip(graces) {
        left.retain(|program| !over(program));
        if left.is_empty() {
            return 0;
        }
        for program in &left {
            say(program, word);
        }
        wait_for_programs(grace, || left.iter().all(|program| over(program)));
    }
    left.retain(|program| !over(program));
    left.len()
}

/// Whether the program of `pane` has ended, asked without waiting for the pane's lock: a lock that is held at the look says no, and the next look asks again. A thread that holds the lock for good
/// leaves the program to be ended by the words, and not waited for.
pub(super) fn program_is_over(pane: &Pane) -> bool {
    pane.pid == 0
        || match pane.inner.try_lock() {
            Ok(inner) => inner.exited.is_some(),
            Err(std::sync::TryLockError::Poisoned(held)) => held.into_inner().exited.is_some(),
            Err(std::sync::TryLockError::WouldBlock) => false,
        }
}

/// Runs `work` on a thread of its own and waits for it `limit` at most: its result, or none when it has not ended by then (it goes on behind, and what it makes is dropped). Where no thread can be had, it is done here.
pub(super) fn within<T: Send + 'static>(limit: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (done, answer) = mpsc::channel();
    let work = Arc::new(Mutex::new(Some(work)));
    let held = work.clone();
    let started = std::thread::Builder::new().name("server-ends-writes".into()).spawn(move || {
        let taken = lock(&held).take();
        if let Some(work) = taken {
            let _ = done.send(work());
        }
    });
    match started {
        Ok(_) => answer.recv_timeout(limit).ok(),
        Err(_) => {
            let taken = lock(&work).take();
            taken.map(|work| work())
        }
    }
}

/// Takes the end for this ask when no ask has it, and says so (`true`). An ask that finds the end already on its way waits for it, for the ceiling and a little more, and says `false`: it must not end the
/// process while the first still has programs to end, which is what a second `Shutdown` did when it found the panes already taken.
pub(super) fn take_the_end(state: &AtomicU8) -> bool {
    if state.compare_exchange(NOT_ENDING, ENDING, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        return true;
    }
    let until = Instant::now() + SHUTDOWN_CEILING + Duration::from_secs(2);
    while state.load(Ordering::Acquire) != ENDED && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

/// The clock of a standalone server that was asked to end: when `after` is over and the clock was not lifted, `expired` is called from a thread of its own. Dropping the clock lifts it.
pub(super) struct Ceiling(Arc<AtomicBool>);

impl Ceiling {
    pub(super) fn start(after: Duration, expired: impl FnOnce() + Send + 'static) -> Ceiling {
        let lifted = Arc::new(AtomicBool::new(false));
        let watching = lifted.clone();
        // With no thread to watch from there is no ceiling, and the server ends as it would have.
        let _ = std::thread::Builder::new().name("server-ceiling".into()).spawn(move || {
            std::thread::sleep(after);
            if !watching.load(Ordering::Acquire) {
                expired();
            }
        });
        Ceiling(lifted)
    }
}

impl Drop for Ceiling {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// What the standalone server does when its ceiling has come and it is still at its end: what runs under this process is asked to end and, a moment after, killed; the key file is taken away; and the
/// process is left with no wait for anything it holds. It takes no lock of the server, for a lock that stalled is what it is for.
pub(super) fn end_this_process() -> ! {
    if let Ok(me) = crate::os_process::Pid::try_from(std::process::id()) {
        let under: Vec<crate::os_process::Pid> =
            procinfo::child_tree(me).into_iter().filter_map(|pid| crate::os_process::Pid::try_from(pid).ok()).collect();
        for pid in &under {
            let _ = crate::os_process::terminate(*pid);
        }
        std::thread::sleep(Duration::from_millis(300));
        for pid in &under {
            let _ = crate::os_process::kill_hard(*pid);
        }
    }
    let _ = std::fs::remove_file(config::socket_path());
    #[cfg(windows)]
    let _ = std::fs::remove_file(config::data_dir().join(PID_FILE));
    leave_at_once()
}

/// Leaves the process with none of the work that `exit` does (the handlers of the program, the flush of what is open): it is what does not wait for a thread that is stuck.
#[cfg(unix)]
fn leave_at_once() -> ! {
    // SAFETY: `_exit` ends the process at once and nothing runs after it.
    unsafe { libc::_exit(0) }
}

#[cfg(windows)]
fn leave_at_once() -> ! {
    std::process::exit(0)
}
