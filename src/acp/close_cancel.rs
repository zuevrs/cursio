//! A Thread that is closed while a turn is at work, for an agent whose own Stop is what ends its commands (`VendorAcpQuirks::commands_end_only_by_cancel`: Hermes Agent). Its terminal tool starts a command
//! where nothing of Cursio's looks, so ending the agent, its group and what is under it left `sleep 301` running (the real check of 2026-12-09, the close and the kill), and the agent's own Stop ended it a
//! second after it was said. So a close says that Stop first (`session/cancel`, the line that the engine gives: `Engine::close_cancel`) and gives the agent a moment (`WAIT`) before it is ended. A Thread with no
//! turn at work, and every agent whose card does not say this, is closed as it always was, with no wait.
//!
//! A Thread is closed in two ways, and each says it. The window's close hangs the program up and its handler (`cli::ended_by`) ends the agent; that handler may not lock, allocate or send on a channel, so it
//! cannot say a line to the agent itself: it knocks on a pipe, and a thread that waits on it says the line by the same `Outbox` that every line to the agent goes by (so what the agent is told is written in
//! the agent's own protocol, however it is bridged), while the handler waits by the clock. The other way is the end of the loop (the keyboard went away, a second Ctrl-C), which says it and waits itself
//! (`say_at_end`). The loop keeps what is to be said after every step (`keep`), for the handler. On Windows the pane is a console and its close is an event and not a signal: the handler of the console's events says the
//! line itself (`by_console`), where it may lock and allocate, and the end of the program is left to the system.
//!
//! WHAT CANNOT BE MENDED FROM HERE: a program that is killed outright (SIGKILL) runs nothing of ours, so nothing is said and the commands stay. The holder of the agent's group (`os_process::guard_group_gently`) is the
//! one thing that outlives it, and it knows the group and nothing of the session.

use super::cli::Outbox;
use std::time::Duration;

/// How long the agent is given to end its commands once it is told to stop, before it is ended. Hermes Agent was recorded ending its command a second after the Stop (`traces/hermes/hermes_question_stop.jsonl`),
/// and a window gives a program that it hangs up 2 s in all, so this is the most that fits in it with the end of the agent after.
pub(super) const WAIT: Duration = Duration::from_millis(1500);

/// The loop is over with a turn at work (the keyboard went away, a second Ctrl-C): the line is said to the agent and it is given a moment before the program goes on to end it. `line` is
/// `Engine::close_cancel`, none for a Thread that has nothing to say, which waits for nothing.
pub(super) fn say_at_end(to: &Outbox, line: Option<String>) {
    if let Some(line) = line
        && to.send(line).is_ok()
    {
        std::thread::sleep(WAIT);
    }
}

#[cfg(unix)]
pub(super) use self::by_signal::{keep, say_from_signal};

/// Windows has no signal to say it from: its pane is a console, and a close of it is an event that a handler of that console hears (`by_console`), which says the line on the thread that the system makes for it.
#[cfg(windows)]
mod by_console;
#[cfg(windows)]
pub(super) use self::by_console::keep;

#[cfg(unix)]
mod by_signal {
    use super::WAIT;
    use crate::acp::cli::{Agent, Replies};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

    /// What a close says, and where: the agent that it is for (by its number), the way to it that does not hold its input open, and the line.
    struct Plan {
        agent: i32,
        to: Replies,
        line: String,
    }

    /// The plan of the Thread, as the loop last kept it: none while nothing is to be said.
    static PLAN: Mutex<Option<Plan>> = Mutex::new(None);

    /// The agent that a line is kept for, or 0: all that the handler of a signal looks at, so a Thread that has nothing to say pays one load.
    static ARMED: AtomicI32 = AtomicI32::new(0);

    /// The end of the pipe that wakes the thread that says the line: -1 until the first plan is kept.
    static KNOCK: AtomicI32 = AtomicI32::new(-1);

    /// Whether a handler is waiting already: a second signal during the first one's wait does not wait again, it ends what it ends.
    static WAITING: AtomicBool = AtomicBool::new(false);

    /// Keeps what a close would say to `agent` now, after a step of the engine: `line` is `Engine::close_cancel`, none for a Thread that has nothing to say, and then nothing is kept and nothing is armed. It is
    /// called once a step, so what it does when the line is the same as before is a comparison.
    pub(in crate::acp) fn keep(agent: Option<&Agent>, line: Option<String>) {
        let (Some(agent), Some(line)) = (agent, line) else {
            if ARMED.swap(0, Ordering::AcqRel) != 0 {
                *PLAN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            }
            return;
        };
        {
            let mut plan = PLAN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if !plan.as_ref().is_some_and(|kept| kept.agent == agent.pid && kept.line == line) {
                *plan = Some(Plan { agent: agent.pid, to: agent.to.replies(), line });
            }
        }
        make_the_saying_thread();
        ARMED.store(agent.pid, Ordering::Release);
    }

    /// Makes, once, the pipe and the thread that says the kept line when the handler of a signal knocks: it is where a lock and an allocation are allowed. A pipe that cannot be made leaves the handler with nothing to
    /// wait for, and the Thread is closed as it was.
    fn make_the_saying_thread() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            if let Some((listen, knock)) = crate::acp::cli::knock_pipe() {
                KNOCK.store(knock, Ordering::Release);
                std::thread::spawn(move || say_when_knocked(listen));
            }
        });
    }

    /// Waits for a knock on `listen` and says what the loop kept. It ends only with the program. It is the one thread that the handler of a signal waits on, so it never takes the signal itself: a handler that ran here
    /// could not hear its own knock.
    fn say_when_knocked(listen: libc::c_int) {
        // SAFETY: a set of our own is filled in, and the mask that is changed is this thread's.
        unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
                libc::sigaddset(&mut set, signal);
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        }
        loop {
            let mut watch = libc::pollfd { fd: listen, events: libc::POLLIN, revents: 0 };
            // SAFETY: polls one descriptor of our own, which this thread alone reads.
            let ready = unsafe { libc::poll(&mut watch, 1, -1) };
            if ready < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return;
            }
            if ready <= 0 {
                continue;
            }
            let mut knocks = [0_u8; 16];
            // SAFETY: reads at most 16 bytes into a local buffer from the pipe's read end, which does not block; what is read is thrown away.
            while unsafe { libc::read(listen, knocks.as_mut_ptr().cast(), knocks.len()) } > 0 {}
            let said = PLAN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_ref().map(|plan| (plan.to.clone(), plan.line.clone()));
            if let Some((to, line)) = said {
                let _ = to.send(line);
            }
        }
    }

    /// The handler of a signal that ends the program (`cli::ended_by`) calls this first, with the number of the agent: where a line is kept for that agent, a thread is knocked on to say it and the handler waits,
    /// by the clock, for `WAIT`, or until the loop says that the turn is over. Where nothing is kept it returns at once. It takes no lock and allocates nothing: a load, a write to a pipe and `nanosleep`.
    pub(in crate::acp) fn say_from_signal(agent: i32) {
        if agent <= 0 || ARMED.load(Ordering::Acquire) != agent {
            return;
        }
        let knock = KNOCK.load(Ordering::Acquire);
        if knock < 0 || WAITING.swap(true, Ordering::AcqRel) {
            return;
        }
        crate::acp::cli::knock(knock);
        let tick = libc::timespec { tv_sec: 0, tv_nsec: 10_000_000 };
        crate::os_process::wait_by_the_clock(
            WAIT.as_nanos() as u64,
            1000,
            crate::os_process::monotonic_nanos,
            || ARMED.load(Ordering::Acquire) != agent,
            || {
                // SAFETY: nanosleep is async-signal-safe.
                unsafe { libc::nanosleep(&tick, std::ptr::null_mut()) };
            },
        );
    }
}
