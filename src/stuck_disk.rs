//! A folder on a mount that never answers (a network share that is gone, a disk that does not wake) holds every program that asks it something until the system gives up, which takes half a
//! minute and more. The window must not be one of those programs: what it asks of a person's folder on the thread that draws it is asked here, on a thread of its own, and waited for only a
//! moment. A folder that has not answered is not asked a second time while the first question is out, so one that never answers holds one thread and no more, and the window says once, quietly,
//! that it is not answering (`not_answering`) and goes on without it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError, mpsc};
use std::time::{Duration, Instant};

/// How long the thread that draws the window waits for a folder that it asks something: a blink. A folder that is slower than that is left alone until it has answered.
pub const PATIENCE: Duration = Duration::from_millis(100);

/// How long what a person asked for by hand (opening a folder) waits for the folder.
pub const PATIENCE_ASKED: Duration = Duration::from_secs(1);

/// How long a question must have been out before the window says that the folder is not answering: a disk that is busy is late, not silent.
const SAID_AFTER: Duration = Duration::from_secs(3);

/// The folders that something was asked of and that have not answered yet, and since when.
fn out() -> MutexGuard<'static, HashMap<PathBuf, Instant>> {
    static OUT: OnceLock<Mutex<HashMap<PathBuf, Instant>>> = OnceLock::new();
    OUT.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

/// What `read` says of `place`, when it says it within `patience`. None when it does not, and at once when something that was asked of the place before has not come back yet. The thread that was
/// asked ends when the system lets it go, and the place can be asked again after that.
pub fn within<T: Send + 'static>(place: &Path, patience: Duration, read: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    {
        let mut asked = out();
        if asked.contains_key(place) {
            return None;
        }
        asked.insert(place.to_path_buf(), Instant::now());
    }
    let (tell, hear) = mpsc::channel();
    let owner = place.to_path_buf();
    // A name and not a sentence: the check of the window's words takes a name with a blank in it for a text that a person reads.
    let spawned = std::thread::Builder::new().name("disk-ask".into()).spawn(move || {
        // The place is free to be asked again when the question has come back, or when it ended some other way.
        let _back = Back(owner);
        let _ = tell.send(read());
    });
    if spawned.is_err() {
        out().remove(place);
        return None;
    }
    hear.recv_timeout(patience).ok()
}

/// A question that is over, however it ended.
struct Back(PathBuf);

impl Drop for Back {
    fn drop(&mut self) {
        out().remove(&self.0);
    }
}

/// Whether something asked of `place` has been out for so long that the place is not answering.
pub fn not_answering(place: &Path) -> bool {
    not_answering_after(place, SAID_AFTER)
}

fn not_answering_after(place: &Path, after: Duration) -> bool {
    out().get(place).is_some_and(|since| since.elapsed() >= after)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    fn place(name: &str) -> PathBuf {
        PathBuf::from(format!("/stuck-disk-test/{name}-{}", std::process::id()))
    }

    /// Waits, for at most two seconds (longer on a slow runner), until nothing is out for `place` any more.
    fn until_it_has_come_back(place: &Path) {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
        while out().contains_key(place) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_folder_that_answers_in_time_gives_its_answer_and_is_asked_again_next_time() {
        let here = place("answers");
        assert_eq!(within(&here, crate::testkit::slack_for(Duration::from_secs(2)), || 7), Some(7));
        assert!(!not_answering_after(&here, Duration::ZERO), "it came back");
        assert_eq!(within(&here, crate::testkit::slack_for(Duration::from_secs(2)), || 8), Some(8));
    }

    #[test]
    fn a_folder_that_never_answers_is_let_go_after_a_moment_and_is_asked_once() {
        let here = place("silent");
        let (release, held) = mpsc::channel::<()>();
        let began = Instant::now();
        assert_eq!(within(&here, crate::testkit::slack_for(Duration::from_millis(50)), move || held.recv().is_ok()), None, "no answer in a moment is none");
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "the caller was not held by it");
        assert!(not_answering_after(&here, Duration::ZERO), "and the folder is the one that is out");
        // The second question is not asked: nothing waits for the first, and the closure is not run.
        let asked = Arc::new(AtomicBool::new(false));
        let again = asked.clone();
        let second = Instant::now();
        assert_eq!(within(&here, crate::testkit::slack_for(Duration::from_secs(5)), move || again.store(true, Ordering::SeqCst)), None);
        assert!(second.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "a folder that has not answered is not waited for again");
        assert!(!asked.load(Ordering::SeqCst), "and not asked again");
        // It comes back at last: the folder is asked again, and answers.
        release.send(()).unwrap();
        until_it_has_come_back(&here);
        assert_eq!(within(&here, crate::testkit::slack_for(Duration::from_secs(2)), || 3), Some(3));
    }

    #[cfg(unix)]
    #[test]
    fn a_pipe_that_nobody_writes_into_stands_in_for_a_file_on_a_mount_that_does_not_answer() {
        let dir = std::env::temp_dir().join(format!("cursio-stuck-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pipe = dir.join("HEAD");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().is_ok_and(|status| status.success()), "a pipe was made");
        let asked = pipe.clone();
        // Opening a pipe to read waits for a writer, as a read of a disk that is gone waits for the disk.
        assert_eq!(within(&dir, crate::testkit::slack_for(Duration::from_millis(100)), move || std::fs::read(&asked).is_ok()), None);
        assert!(not_answering_after(&dir, Duration::ZERO));
        // A writer comes, the read ends, and the folder answers again.
        drop(std::fs::OpenOptions::new().write(true).open(&pipe).unwrap());
        until_it_has_come_back(&dir);
        assert_eq!(within(&dir, crate::testkit::slack_for(Duration::from_secs(2)), || 1), Some(1));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
