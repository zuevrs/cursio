//! What the tests of the host share: a folder for each plugin, limits that put a deadline soon (and limits that never get in the way), a VM started from a script, and a
//! function of the program that a test holds shut. No test of the host holds a time to a bound: it waits for a state, and the deadline of that wait only ends a hang.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value as Json;

use super::{Failure, Limits, Native, Pending, Spec, Vm};
use crate::testkit::slack_for;

/// An empty folder that belongs to the test and goes when its thread ends.
pub(super) fn scratch(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("luau-{name}"))
}

/// A plugin folder with these files in it. A name may have folders in it (`lib/cards.luau`).
pub(super) fn plugin(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = scratch(name);
    for (file, text) in files {
        let path = folder.join(file);
        fs::create_dir_all(path.parent().expect("a parent folder")).expect("a folder");
        fs::write(&path, text).expect("a file");
    }
    folder
}

/// Limits for a test that wants a deadline soon. The time to answer after it is long, so that a loaded machine does not make the caller give up before the engine has
/// stopped the script, which is what the tests mean to see.
pub(super) fn quick() -> Limits {
    Limits {
        call: slack_for(Duration::from_millis(300)),
        load: slack_for(Duration::from_millis(500)),
        grace: slack_for(Duration::from_secs(3)),
        ..Limits::default()
    }
}

/// Limits that a test never meets: it holds a call for as long as it needs and a hang ends after minutes, not at a deadline of the host's.
pub(super) fn patient() -> Limits {
    Limits { call: Duration::from_secs(60), load: Duration::from_secs(60), grace: Duration::from_secs(60), ..Limits::default() }
}

/// Waits until `ready` is true and says whether it came true. A test waits for a state; the deadline here is for a state that never comes.
pub(super) fn wait_until(mut ready: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + slack_for(Duration::from_secs(30));
    while !ready() {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(2));
    }
    true
}

/// The answer of a call that was sent, once it is in (`Pending::poll` is asked until it says).
pub(super) fn answer_of(pending: &mut Pending) -> Option<Result<Json, Failure>> {
    let mut answer = None;
    wait_until(|| {
        answer = pending.poll();
        answer.is_some()
    });
    answer
}

/// A function of the program that does not return until the test opens it, so that a call can be held in flight for as long as the test needs and the test guesses no time.
pub(super) struct Gate {
    entered: Arc<AtomicBool>,
    passed: Arc<AtomicBool>,
    open: Arc<(Mutex<bool>, Condvar)>,
}

impl Gate {
    pub(super) fn new() -> Gate {
        Gate { entered: Arc::new(AtomicBool::new(false)), passed: Arc::new(AtomicBool::new(false)), open: Arc::new((Mutex::new(false), Condvar::new())) }
    }

    /// The function, as `cursio.NAME()`.
    pub(super) fn native(&self, name: &'static str) -> Native {
        let (entered, passed, open) = (self.entered.clone(), self.passed.clone(), self.open.clone());
        Native::new(name, move |_| {
            entered.store(true, Ordering::SeqCst);
            let (flag, signal) = &*open;
            let held = flag.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = signal.wait_timeout_while(held, slack_for(Duration::from_secs(60)), |opened| !*opened);
            passed.store(true, Ordering::SeqCst);
            Ok(Json::Null)
        })
    }

    /// Whether a call has reached the function.
    pub(super) fn wait_entered(&self) -> bool {
        wait_until(|| self.entered.load(Ordering::SeqCst))
    }

    /// Whether the function has returned.
    pub(super) fn passed(&self) -> bool {
        self.passed.load(Ordering::SeqCst)
    }

    /// Lets every call that waits (and every later one) through.
    pub(super) fn open(&self) {
        let (flag, signal) = &*self.open;
        *flag.lock().unwrap_or_else(PoisonError::into_inner) = true;
        signal.notify_all();
    }
}

/// A spec whose plugin is the one file `main.luau`.
pub(super) fn spec(name: &str, main: &str) -> Spec {
    Spec::new(name, plugin(name, &[("main.luau", main)]))
}

/// The VM of a script, with the default limits.
pub(super) fn start(name: &str, main: &str) -> Vm {
    Vm::start(spec(name, main)).expect("the plugin starts")
}

/// The VM of a script, with limits and natives of the test's choosing.
pub(super) fn start_with(name: &str, main: &str, limits: Limits, natives: Vec<Native>) -> Result<Vm, Failure> {
    let mut spec = spec(name, main);
    spec.limits = limits;
    spec.natives = natives;
    Vm::start(spec)
}
