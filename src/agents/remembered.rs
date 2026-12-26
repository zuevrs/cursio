//! A yes or a no that costs a program's run to find, kept for a while and found again without making anyone wait for it.
//!
//! The ask of the person's login shell (`agents::login_shell_output`) takes as long as their startup files do, and is given up after eight seconds. The code that starts a pane
//! wants such an answer (`agents::codex_has_no_daemon`) and used to be the one that asked, with a lock held: a slow shell stalled that pane's start, and the start of every pane
//! behind it, each time the answer had run out. Here the ask is made by a thread of its own, one at a time. Whoever wants the answer takes the last one at once, even when it has
//! run out, and the next is found meanwhile. Only the first ask, with no answer yet to take, is waited for, by everyone who needs it and for a bounded time.

use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

struct State {
    /// The terminal probe belongs to the shell copy that started it.
    program: Option<PathBuf>,
    /// The last answer, and when it was found.
    last: Option<(Instant, bool)>,
    /// An ask is on its way, so that no second one is begun.
    asking: bool,
}

/// One answer that is asked for again when it is old (`get`).
pub(crate) struct Remembered {
    state: Mutex<State>,
    /// Told when an ask ends.
    ended: Condvar,
}

impl Remembered {
    pub(crate) const fn new() -> Self {
        Remembered { state: Mutex::new(State { program: None, last: None, asking: false }), ended: Condvar::new() }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The answer. The last one is given at once whenever there is one, and when it is `fresh` old or older the next is asked for on a thread of its own (never two asks
    /// together). With no answer yet, the ask that is on its way (or the one that this call begins) is waited for, at most `wait`; where it did not come in time the answer
    /// is `false`, which is what the callers do when they know nothing of the program.
    pub(crate) fn get(&'static self, fresh: Duration, wait: Duration, ask: fn() -> bool) -> bool {
        let program = super::copies::shell_folder("codex");
        let began = Instant::now();
        let (known, begin) = {
            // Share the wait budget with an older probe. Let it finish under its
            // original key before starting the first probe of the new copy.
            let (mut state, _) = self
                .ended
                .wait_timeout_while(self.lock(), wait, |state| state.asking && state.program != program)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if state.asking && state.program != program {
                return false;
            }
            if state.program != program {
                state.last = None;
                state.program = program.clone();
            }
            let begin = !state.asking && state.last.is_none_or(|(when, _)| when.elapsed() >= fresh);
            state.asking |= begin;
            (state.last, begin)
        };
        if begin {
            self.begin(ask);
        }
        if let Some((_, answer)) = known {
            return answer;
        }
        // Here nothing is known, and an ask is on its way: it ends with an answer, or without one when it fell, and either way those who wait are told.
        let (state, _) = self
            .ended
            .wait_timeout_while(self.lock(), wait.saturating_sub(began.elapsed()), |state| state.program == program && state.last.is_none() && state.asking)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.program == program && state.last.is_some_and(|(_, answer)| answer)
    }

    /// Begins the ask on a thread of its own. Where the computer has no thread to give (a person's own limit on processes), the ask is made here, as it was before.
    fn begin(&'static self, ask: fn() -> bool) {
        let spawned = std::thread::Builder::new().name("remembered ask".into()).spawn(move || self.ends(std::panic::catch_unwind(ask).ok()));
        if spawned.is_err() {
            self.ends(std::panic::catch_unwind(ask).ok());
        }
    }

    /// An ask is over, with its answer (`None` when it fell): it is the last one from now on, and those who wait are told.
    fn ends(&self, answer: Option<bool>) {
        let mut state = self.lock();
        state.asking = false;
        if let Some(answer) = answer {
            state.last = Some((Instant::now(), answer));
        }
        drop(state);
        self.ended.notify_all();
    }
}
