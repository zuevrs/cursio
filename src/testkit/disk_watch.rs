//! Tests only: a count of what the program asks of the disk about the places that a test watches, and a stand-in for the places that no test may reach.
//!
//! The program follows the links of a path in one place, `os_fs::canonicalize`, and what shows a person a folder (the label of a project, a list of projects, the place of a project) asks it there, on whichever thread asks: the
//! window's own thread hands the question to a thread of the disk's own (`stuck_disk`), so a count that a test keeps on its thread would see none of it. A test puts a `Watch` on a place, and every path below it that
//! `canonicalize` is asked about, from any thread, is written down in the order it came.
//!
//! A share or a device of Windows (`os_fs::is_far`) below a watch is answered "not found" at once and is never given to the system: to ask the system about one is to go to the network, with the name of the person and a hash of
//! the password, and a test that counts what the program asks about a share must not be what asks. The computers in such a test are made up and no name in it is looked up. A Unix has no share, so there nothing is answered
//! for: what is below a watch is asked of the disk as it always is, and a test names a place of its own that is not there.
//!
//! A watch that stalls (`Watch::stalling`) is the stand-in for a mount that has stopped answering: a call that asks it does not come back, and says no more than a call that is stuck in the system does, until the test opens the
//! watch (or drops it). The thread that asked is held where the program asks, so what is tried on it is the program's own and not a test's guess at what a stuck folder does. The thread of the test that made the watch is
//! never held: it is the one that opens the gate, and in a test of a window it is also the thread that draws, which a real window never leaves to a folder (`stuck_disk`).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// One watch: the place, and what was asked about below it since the last `take`.
struct Held {
    id: usize,
    under: PathBuf,
    asked: Vec<PathBuf>,
    /// Where the calls that ask below the place are held, when the watch stalls, and the thread of the test that made the watch: its own calls go by.
    gate: Option<(Arc<Gate>, std::thread::ThreadId)>,
}

/// A place that does not answer: the calls that come to it wait here until a test lets them go.
#[derive(Default)]
struct Gate {
    state: Mutex<GateState>,
    changed: Condvar,
}

#[derive(Default)]
struct GateState {
    open: bool,
    /// How many calls wait at the gate now.
    waiting: usize,
}

impl Gate {
    fn state(&self) -> MutexGuard<'_, GateState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds the call that came until the gate is opened. A test that forgets to open it does not keep the thread for ever.
    fn pass(&self) {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        let mut state = self.state();
        state.waiting += 1;
        self.changed.notify_all();
        while !state.open {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            state = self.changed.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        state.waiting -= 1;
        self.changed.notify_all();
    }

    fn open(&self) {
        self.state().open = true;
        self.changed.notify_all();
    }
}

/// The watches that are held now.
fn held() -> MutexGuard<'static, Vec<Held>> {
    static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A watch on a place and on all that is below it, held until it is dropped.
pub struct Watch {
    id: usize,
    gate: Option<Arc<Gate>>,
}

impl Watch {
    /// Watches `under` and everything below it, from now on.
    pub fn on(under: &Path) -> Watch {
        Watch::with(under, None)
    }

    /// Watches `under` as `on` does, and holds every call that is made below it, from any thread but the one that made the watch, until `open` or until the watch is dropped: the stand-in for a mount that has stopped answering.
    /// The place itself is a real one, so what is not held (a folder beside it) is asked of the disk as it always is.
    pub fn stalling(under: &Path) -> Watch {
        Watch::with(under, Some(Arc::new(Gate::default())))
    }

    fn with(under: &Path, gate: Option<Arc<Gate>>) -> Watch {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        held().push(Held { id, under: under.to_path_buf(), asked: Vec::new(), gate: gate.clone().map(|gate| (gate, std::thread::current().id())) });
        Watch { id, gate }
    }

    /// Lets the calls that are held go on, and the ones that come after it. A watch that does not stall has none.
    pub fn open(&self) {
        if let Some(gate) = &self.gate {
            gate.open();
        }
    }

    /// How many calls are held now.
    pub fn stalled_calls(&self) -> usize {
        self.gate.as_ref().map_or(0, |gate| gate.state().waiting)
    }

    /// Waits until `count` calls are held, so that what a test does next is not before a call that is on its way.
    pub fn until_held(&self, count: usize) {
        let gate = self.gate.as_ref().expect("a watch that stalls holds calls");
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        let mut state = gate.state();
        while state.waiting < count {
            let left = until.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "{count} calls were not held; {} are", state.waiting);
            state = gate.changed.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// The paths that were asked about since the last call, in the order they came, each as `canonicalize` was given it.
    pub fn take(&self) -> Vec<PathBuf> {
        held().iter_mut().find(|one| one.id == self.id).map(|one| std::mem::take(&mut one.asked)).unwrap_or_default()
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // The calls that are held go on: a thread must not stay in a test that is over.
        self.open();
        held().retain(|one| one.id != self.id);
    }
}

/// What `os_fs::canonicalize` asks before it asks the system: the question is written down for each watch that holds the path, and a share or a device under a watch is answered with no call of the system. None: the system
/// is asked as always. A call below a watch that stalls waits here until the watch is opened (`Watch::stalling`).
pub(crate) fn meet(path: &Path) -> Option<io::Result<PathBuf>> {
    let (answer, gates) = {
        let mut watches = held();
        let mut watched = false;
        let mut gates = Vec::new();
        for one in watches.iter_mut().filter(|one| crate::os_fs::is_within(path, &one.under)) {
            one.asked.push(path.to_path_buf());
            watched = true;
            gates.extend(one.gate.iter().filter(|(_, owner)| *owner != std::thread::current().id()).map(|(gate, _)| gate.clone()));
        }
        let answer = (watched && crate::os_fs::is_far(path)).then(|| Err(io::Error::new(io::ErrorKind::NotFound, "a share or a device is not reached by a test")));
        (answer, gates)
    };
    // The watches are not held while a call waits: the other threads that ask go on, and the test that opens the gate is one of them.
    for gate in gates {
        gate.pass();
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_watch_writes_down_what_is_asked_below_it_from_any_thread_and_only_that() {
        let outer = crate::testkit::scratch::fresh("disk-watch");
        let (inside, beside) = (outer.join("watched").join("a"), outer.join("beside"));
        let watch = Watch::on(&outer.join("watched"));
        let (one, two) = (inside.clone(), beside.clone());
        let by_a_thread = std::thread::spawn(move || {
            let _ = crate::os_fs::canonical(one);
            let _ = crate::os_fs::canonical(two);
        });
        by_a_thread.join().unwrap();
        let _ = crate::os_fs::canonical(&inside);
        assert_eq!(watch.take(), [inside.clone(), inside], "what was asked below the watch, from either thread, and not what was asked beside it");
        assert!(watch.take().is_empty(), "and each is told once");
        let other = Watch::on(&outer);
        let _ = crate::os_fs::canonical(&beside);
        assert_eq!(other.take(), [beside], "a second watch has its own list");
        drop(other);
        let _ = crate::os_fs::canonical(outer.join("watched"));
        assert_eq!(watch.take().len(), 1, "a watch that is dropped is let go and the one beside it goes on");
    }

    #[test]
    fn a_stalling_watch_holds_the_calls_below_it_until_it_is_opened_and_lets_the_others_by() {
        let outer = crate::testkit::scratch::fresh("disk-stall");
        let (stuck, beside) = (outer.join("stuck"), outer.join("beside"));
        std::fs::create_dir_all(&stuck).unwrap();
        std::fs::create_dir_all(&beside).unwrap();
        let watch = Watch::stalling(&stuck);
        let done = Arc::new(AtomicUsize::new(0));
        let asking = {
            let (path, done) = (stuck.clone(), done.clone());
            std::thread::spawn(move || {
                let _ = crate::os_fs::canonical(&path);
                done.fetch_add(1, Ordering::SeqCst);
            })
        };
        watch.until_held(1);
        assert!(crate::os_fs::canonical(&stuck).is_ok(), "the thread of the test that made the watch is not held: it is the one that opens it");
        assert_eq!(watch.stalled_calls(), 1, "and it is not counted among the calls that are held");
        assert!(crate::os_fs::canonical(&beside).is_ok(), "what is beside the stalled place is asked as always");
        assert_eq!(done.load(Ordering::SeqCst), 0, "the call below the watch has not come back");
        assert_eq!(watch.stalled_calls(), 1);
        watch.open();
        asking.join().unwrap();
        assert_eq!(done.load(Ordering::SeqCst), 1);
        assert_eq!(watch.stalled_calls(), 0);
        assert!(crate::os_fs::canonical(&stuck).is_ok(), "a watch that is open holds nothing");
    }

    #[cfg(windows)]
    #[test]
    fn a_share_under_a_watch_is_answered_not_found_and_one_that_is_not_watched_is_left_alone() {
        let host = format!("probe-watch-{}", std::process::id());
        let share = PathBuf::from(format!(r"\\{host}\share"));
        let watch = Watch::on(&share);
        for spelling in [format!(r"\\{host}\share\app"), format!("//{host}/share/app"), format!(r"\\?\UNC\{host}\share\app"), format!(r"\\{host}\SHARE")] {
            let told = crate::os_fs::canonical(&spelling);
            assert_eq!(told.map_err(|error| error.kind()), Err(io::ErrorKind::NotFound), "{spelling}: told that it is not there, with no call of the system");
        }
        assert_eq!(watch.take().len(), 4, "and each was written down, in whichever spelling it came");
        // Not watched: the question goes on to the system, so it is asked of a place of this computer that is not there.
        assert!(meet(Path::new(&format!(r"C:\probe-watch-{}\app", std::process::id()))).is_none());
    }
}
