//! Tests only: a count of what the program asks of the disk about the places that a test watches, and a stand-in for the places that no test may reach.
//!
//! The program follows the links of a path in one place, `os_fs::canonicalize`, and what shows a person a folder (the label of a project, a list of projects, the place of a project) asks it there, on whichever thread asks: the
//! window's own thread hands the question to a thread of the disk's own (`stuck_disk`), so a count that a test keeps on its thread would see none of it. A test puts a `Watch` on a place, and every path below it that
//! `canonicalize` is asked about, from any thread, is written down in the order it came.
//!
//! A share or a device of Windows (`os_fs::is_far`) below a watch is answered "not found" at once and is never given to the system: to ask the system about one is to go to the network, with the name of the person and a hash of
//! the password, and a test that counts what the program asks about a share must not be what asks. The computers in such a test are made up and no name in it is looked up. A Unix has no share, so there nothing is answered
//! for: what is below a watch is asked of the disk as it always is, and a test names a place of its own that is not there.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// One watch: the place, and what was asked about below it since the last `take`.
struct Held {
    id: usize,
    under: PathBuf,
    asked: Vec<PathBuf>,
}

/// The watches that are held now.
fn held() -> MutexGuard<'static, Vec<Held>> {
    static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A watch on a place and on all that is below it, held until it is dropped.
pub struct Watch {
    id: usize,
}

impl Watch {
    /// Watches `under` and everything below it, from now on.
    pub fn on(under: &Path) -> Watch {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        held().push(Held { id, under: under.to_path_buf(), asked: Vec::new() });
        Watch { id }
    }

    /// The paths that were asked about since the last call, in the order they came, each as `canonicalize` was given it.
    pub fn take(&self) -> Vec<PathBuf> {
        held().iter_mut().find(|one| one.id == self.id).map(|one| std::mem::take(&mut one.asked)).unwrap_or_default()
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        held().retain(|one| one.id != self.id);
    }
}

/// What `os_fs::canonicalize` asks before it asks the system: the question is written down for each watch that holds the path, and a share or a device under a watch is answered with no call of the system. None: the system
/// is asked as always.
pub(crate) fn meet(path: &Path) -> Option<io::Result<PathBuf>> {
    let mut watches = held();
    let mut watched = false;
    for one in watches.iter_mut().filter(|one| crate::os_fs::is_within(path, &one.under)) {
        one.asked.push(path.to_path_buf());
        watched = true;
    }
    (watched && crate::os_fs::is_far(path)).then(|| Err(io::Error::new(io::ErrorKind::NotFound, "a share or a device is not reached by a test")))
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
