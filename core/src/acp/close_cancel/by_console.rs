//! The Stop that a close says first, said from the handler of a console's events (Windows). A pane there is a pseudo-console, and the way a server hangs a program up is to close that console, which tells the programs on it
//! that their window is gone (`CTRL_CLOSE_EVENT`); Ctrl-C and Ctrl-Break come the same way, and so do a logoff and a shutdown. The program is not told by a signal, and the window that a person closes is another program, so
//! this is what the program really gets. The system calls the handler of such an event on a thread of its own, where a lock, an allocation and a send on a channel are all allowed (the handler of a signal on a Unix is none
//! of that, which is why `by_signal` knocks on a pipe): so the handler says the line that the loop kept by the `Outbox` that every line to the agent goes by, waits for the agent by the clock (`WAIT`) or until the loop says
//! that the turn is over, and then says that it did not handle the event. That leaves the end of the program to the system, as it always was: the program ends, and the job that holds the agent's group ends what it holds.

use super::WAIT;
use crate::acp::cli::{Agent, Replies};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

#[link(name = "kernel32")]
unsafe extern "system" {
    // Declared as `os_conpty` declares it (the handler is a plain address), so that the two do not clash.
    fn SetConsoleCtrlHandler(handler: *const c_void, add: i32) -> i32;
}

/// What a close says, and where: the agent that it is for (by its number), the way to it that does not hold its input open, and the line.
struct Plan {
    agent: i32,
    to: Replies,
    line: String,
}

/// The plan of the Thread, as the loop last kept it: none while nothing is to be said.
static PLAN: Mutex<Option<Plan>> = Mutex::new(None);

/// The agent that a line is kept for, or 0: what the handler looks at first, so a Thread that has nothing to say pays one load.
static ARMED: AtomicI32 = AtomicI32::new(0);

/// Whether a handler is waiting already: a second event during the first one's wait does not wait again, it ends what it ends.
static WAITING: AtomicBool = AtomicBool::new(false);

/// Keeps what a close would say to `agent` now, after a step of the engine: `line` is `Engine::close_cancel`, none for a Thread that has nothing to say, and then nothing is kept and nothing is armed. It is called once a
/// step, so what it does when the line is the same as before is a comparison. The handler is put in place with the first line that is kept, and stays.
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
    listen();
    ARMED.store(agent.pid, Ordering::Release);
}

/// Puts the handler in place, once. Where the system refuses, a Thread that is closed is ended as it was, with no Stop said first.
fn listen() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: gives the system a function of ours that it calls with the number of an event, and no memory of ours.
        unsafe { SetConsoleCtrlHandler(said_by_the_console as *const c_void, 1) };
    });
}

/// `CTRL_C_EVENT`, `CTRL_BREAK_EVENT`, `CTRL_CLOSE_EVENT`, `CTRL_LOGOFF_EVENT` and `CTRL_SHUTDOWN_EVENT`: the events that end a program.
fn ends_the_program(event: u32) -> bool {
    matches!(event, 0 | 1 | 2 | 5 | 6)
}

/// The handler of the console's events. It never says that it handled one (zero): the end of the program is the system's, after the moment that the agent was given.
extern "system" fn said_by_the_console(event: u32) -> i32 {
    if ends_the_program(event) {
        say_the_stop_and_wait();
    }
    0
}

/// Says the line that the loop kept to the agent it is kept for and waits `WAIT`, or until the loop says that the turn is over. Where nothing is kept it returns at once.
fn say_the_stop_and_wait() {
    let agent = ARMED.load(Ordering::Acquire);
    if agent <= 0 || WAITING.swap(true, Ordering::AcqRel) {
        return;
    }
    let said = PLAN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_ref().filter(|plan| plan.agent == agent).map(|plan| (plan.to.clone(), plan.line.clone()));
    let Some((to, line)) = said else {
        return;
    };
    if to.send(line).is_err() {
        return;
    }
    let began = Instant::now();
    while began.elapsed() < WAIT && ARMED.load(Ordering::Acquire) == agent {
        std::thread::sleep(Duration::from_millis(10));
    }
}
