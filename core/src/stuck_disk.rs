//! A folder on a mount that never answers (a network share that is gone, a disk that does not wake) holds every program that asks it something until the system gives up, which takes half a
//! minute and more. The window must not be one of those programs: what it asks of a person's folder on the thread that draws it is asked here, on a thread of its own, and waited for only a
//! moment. A folder that has not answered is not asked a second time while the first question is out, so one that never answers holds one thread and no more, and the window says once, quietly,
//! that it is not answering (`not_answering`) and goes on without it.
//!
//! The threads that answer are kept for the next question, as many as there are questions out at once: the window asks every folder of its tabs about once a second, and a thread that is made
//! and ended for each of those questions was most of what the idle window spent on its folders. A question never waits for a thread that is held by a folder that does not answer: when every
//! thread is busy another is made.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, mpsc};
use std::time::{Duration, Instant};

mod late;
// What the window's Thread asks of the files that it names: a build without the window has no one to read them.
#[allow(unused_imports)]
pub use late::{Hearing, files_among, files_among_as_last_said, hear_late, is_out, late_answers};
#[cfg(any(test, test_support))]
pub use late::{ASKED_LATE_HERE, PATIENCE_QUICK, QUICK_HERE, WAITED_LATE_HERE, held_disk, said_of, slow_disk, until_said};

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

/// How long a thread that answered for folders waits for the next question before it ends. The questions come in bursts, so a thread that waits this long is the one that answers the next burst.
const KEPT_FOR: Duration = Duration::from_secs(10);

/// A question for a folder, as it is handed to a thread: it asks, tells the answer to the one that waits for it, and lets the folder go.
type Question = Box<dyn FnOnce() + Send + 'static>;

/// The threads that answer for folders, and the questions that no thread has taken yet.
#[derive(Default)]
struct Threads {
    waiting: VecDeque<Question>,
    /// How many threads wait for a question now.
    idle: usize,
}

fn threads() -> &'static (Mutex<Threads>, Condvar) {
    static THREADS: OnceLock<(Mutex<Threads>, Condvar)> = OnceLock::new();
    THREADS.get_or_init(Default::default)
}

fn held(threads: &Mutex<Threads>) -> MutexGuard<'_, Threads> {
    threads.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Gives a question to a thread that waits for one, or makes a thread for it when every thread there is is busy: a question must never stand behind a folder that does not answer, so there are
/// as many threads as questions that are out at the same time. False when no thread could be made.
fn hand_over(question: Question) -> bool {
    let (state, wake) = threads();
    let mut state = held(state);
    state.waiting.push_back(question);
    // Each thread that waits takes one question: when there are more questions than threads that wait, one more thread is needed.
    if state.waiting.len() <= state.idle {
        wake.notify_one();
        return true;
    }
    // A name and not a sentence: the check of the window's words takes a name with a blank in it for a text that a person reads.
    if std::thread::Builder::new().name("disk-ask".into()).spawn(answer).is_err() {
        state.waiting.pop_back();
        return false;
    }
    #[cfg(any(test, test_support))]
    MADE_HERE.with(|made| made.set(made.get() + 1));
    true
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How many threads the questions of a test's thread have made (`hand_over`): a question that finds a thread waiting makes none, and that is what a test counts to tell that the threads are kept.
    pub static MADE_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A thread of the pool: takes the questions that come, and ends when none has come for a while.
fn answer() {
    let (state, wake) = threads();
    let mut state_now = held(state);
    loop {
        if let Some(question) = state_now.waiting.pop_front() {
            drop(state_now);
            // A question that panics ends itself (its folder is let go with it) and not the thread.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(question));
            state_now = held(state);
            continue;
        }
        state_now.idle += 1;
        let (woken, timeout) = wake.wait_timeout(state_now, KEPT_FOR).unwrap_or_else(PoisonError::into_inner);
        state_now = woken;
        state_now.idle -= 1;
        if timeout.timed_out() && state_now.waiting.is_empty() {
            return;
        }
    }
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How many questions the thread that runs a test has asked (`within`): what a window test counts to tell what is asked of a folder on the thread that draws.
    pub static ASKED_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What `read` says of `place`, when it says it within `patience`. None when it does not, and at once when something that was asked of the place before has not come back yet. The thread that was
/// asked ends when the system lets it go, and the place can be asked again after that.
pub fn within<T: Send + 'static>(place: &Path, patience: Duration, read: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    begin(place, read, drop)?.wait(patience)
}

/// The one that asked, waiting for the answer to a question that was handed to a thread (`begin`).
struct Hear<T> {
    from: mpsc::Receiver<T>,
    /// Whether the one that asked has gone on without the answer: the thread that has it keeps it for whoever asks next (`begin`).
    given_up: Arc<AtomicBool>,
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How long the thread that runs a test has waited for folders in all (`Hear::wait`): what a frame of a window costs that is no work of its own, and what a test of a look that must not wait for a slow
    /// folder reads before and after it.
    pub static WAITED_HERE: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
}

impl<T> Hear<T> {
    /// The answer, when it comes within `patience`. After that the question is let go of: its answer is not waited for, and the thread that has it tells it to the `late` that `begin` was given.
    fn wait(self, patience: Duration) -> Option<T> {
        #[cfg(any(test, test_support))]
        let began = Instant::now();
        let heard = self.hear(patience);
        #[cfg(any(test, test_support))]
        WAITED_HERE.with(|waited| waited.set(waited.get() + began.elapsed()));
        heard
    }

    fn hear(self, patience: Duration) -> Option<T> {
        if let Ok(answer) = self.from.recv_timeout(patience) {
            return Some(answer);
        }
        self.given_up.store(true, Ordering::SeqCst);
        // An answer that came between the end of the wait and the word that the question is let go of is not lost.
        self.from.try_recv().ok()
    }
}

/// The first half of `within`: hands the question `read` for `place` to a thread, and gives back where its answer comes. None when something that was asked of the place before has not come back yet, and
/// when no thread could be made. When the answer comes after the one that asked has let it go (`Hear::wait`), it is given to `late` and not thrown away, before the place is let go, so that the next
/// look at the place finds it kept.
fn begin<T: Send + 'static>(place: &Path, read: impl FnOnce() -> T + Send + 'static, late: impl FnOnce(T) + Send + 'static) -> Option<Hear<T>> {
    #[cfg(any(test, test_support))]
    ASKED_HERE.with(|asked| asked.set(asked.get() + 1));
    {
        let mut asked = out();
        if asked.contains_key(place) {
            return None;
        }
        asked.insert(place.to_path_buf(), Instant::now());
    }
    let (tell, from) = mpsc::channel();
    let given_up = Arc::new(AtomicBool::new(false));
    let owner = place.to_path_buf();
    let gone_on = given_up.clone();
    let handed = hand_over(Box::new(move || {
        // The place is free to be asked again when the question has come back, or when it ended some other way, and that is before the one that waits is told: it may ask again at once.
        #[cfg(any(test, test_support))]
        let place = owner.clone();
        let back = Back(owner);
        let answer = read();
        #[cfg(any(test, test_support))]
        late::slowed(&place);
        if gone_on.load(Ordering::SeqCst) {
            late(answer);
            drop(back);
            return;
        }
        drop(back);
        if let Err(mpsc::SendError(answer)) = tell.send(answer) {
            late(answer);
        }
    }));
    if !handed {
        out().remove(place);
        return None;
    }
    Some(Hear { from, given_up })
}

/// A question that is over, however it ended.
struct Back(PathBuf);

impl Drop for Back {
    fn drop(&mut self) {
        out().remove(&self.0);
    }
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How long a question must have been out, on the thread that runs a test, before the folder is said not to answer (`not_answering`): a test of the words that say so takes it down to nothing and waits for no clock.
    pub static SAID_AFTER_HERE: std::cell::Cell<Duration> = const { std::cell::Cell::new(SAID_AFTER) };
}

/// Whether something asked of `place` has been out for so long that the place is not answering.
pub fn not_answering(place: &Path) -> bool {
    #[cfg(any(test, test_support))]
    {
        not_answering_after(place, SAID_AFTER_HERE.with(std::cell::Cell::get))
    }
    #[cfg(not(any(test, test_support)))]
    {
        not_answering_after(place, SAID_AFTER)
    }
}

fn not_answering_after(place: &Path, after: Duration) -> bool {
    out().get(place).is_some_and(|since| since.elapsed() >= after)
}

/// How long a look (a frame, a key, a tick of the window) waits for a folder: a blink (`PATIENCE`). A test waits longer, because a thread that is late on a busy machine is no folder that does not answer;
/// the stand-in for one in a test is a question that is out for it (`within`), which is turned away at once whatever the patience.
pub fn patience() -> Duration {
    if cfg!(any(test, test_support)) { Duration::from_secs(5) } else { PATIENCE }
}

/// The place that a kind of look at `folder` asks under (`looked`). It is a name for the question and no path that is ever opened: a look that is out for a slow folder does not turn away the looks of
/// another kind at it, and what the Files panel asks of the folder itself (`within(folder, ..)`) is no one's but its own.
pub fn place_of(kind: &str, folder: &Path) -> PathBuf {
    folder.join(format!(".{kind}.look"))
}

/// What `read` says of what lies in or under `folder` for a look of `kind`, when it says it within `patience()`: ONE question for the whole look, so that the paths a look asks about (every file that a row
/// offers, every folder that a layout keeps) cost one hand-over and not one each. None when the folder did not answer, and at once while an earlier look of this kind has not come back.
pub fn looked<T: Send + 'static>(kind: &str, folder: &Path, read: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    within(&place_of(kind, folder), patience(), read)
}

/// The folder that a path is asked about under (`looked_in`): the folder it is in, so that the folders of one mount are one place; the path itself where it has none.
fn folder_of(path: &Path) -> &Path {
    path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(path)
}

/// What `read` says of `path` for a look of `kind`, asked under the folder that holds it (`looked`): the files of one folder are one place, so a folder that does not answer holds the first look at one of its files for a blink
/// and the others, in the same frame and in the frames after it, not at all.
pub fn looked_in<T: Send + 'static>(kind: &str, path: &Path, read: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    looked(kind, folder_of(path), read)
}

/// Whether `path` is a folder, as the disk says it within a blink: none when the disk did not answer, which is not known to be gone. The question is asked under the folder that holds the path (`looked`), so the
/// paths of one mount that does not answer hold one thread between them and one blink of the first look, and every look after it is turned away at once.
pub fn is_dir_in(kind: &str, path: &Path) -> Option<bool> {
    let asked = path.to_path_buf();
    looked(kind, folder_of(path), move || asked.is_dir())
}

/// `is_dir_in` for a file.
pub fn is_file_in(kind: &str, path: &Path) -> Option<bool> {
    let asked = path.to_path_buf();
    looked(kind, folder_of(path), move || asked.is_file())
}

/// `is_dir_in` for the question whether a path is there at all.
pub fn exists_in(kind: &str, path: &Path) -> Option<bool> {
    let asked = path.to_path_buf();
    looked(kind, folder_of(path), move || asked.exists())
}

/// Which of `paths` are folders, asked together as one question under the folder of the first (the roots of a layout lie in a few places, and a look that asks each of them in turn would wait a blink
/// for each of the folders of a mount that does not answer). None when the disk did not answer; a layout keeps what it is not told is gone.
pub fn dirs_among(kind: &str, paths: &[PathBuf]) -> Option<Vec<bool>> {
    among(kind, paths, |path| path.is_dir())
}

/// What `ask` says of each of `paths`, one answer for each and in their order, asked together as ONE question under the folder of the first (`looked`): the paths that one look names lie in a few places, and a look that
/// asked each of them in turn would wait a blink for each of the paths of a mount that does not answer. None when the disk did not answer, and at once while an earlier look of this kind has not come back.
pub fn among<T: Send + 'static>(kind: &str, paths: &[PathBuf], ask: impl Fn(&Path) -> T + Send + 'static) -> Option<Vec<T>> {
    let first = paths.first()?;
    let asked = paths.to_vec();
    looked(kind, folder_of(first), move || asked.iter().map(|path| ask(path)).collect())
}

/// How long what a person asked for by hand waits for a folder (a drop, a pick, a paste, a press on a card): `PATIENCE_ASKED`, and not a blink, so that a share that is a little slow is no share that is gone. A test
/// waits longer, as it does for `patience`: a thread that is late on a busy machine is no folder that does not answer.
pub fn patience_asked() -> Duration {
    if cfg!(any(test, test_support)) { Duration::from_secs(5) } else { PATIENCE_ASKED }
}

/// `looked_in` for what a person asked for by hand: it waits `patience_asked()`. A path whose folder did not answer says none, and the one who asked goes on without it.
pub fn asked_in<T: Send + 'static>(kind: &str, path: &Path, read: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    within(&place_of(kind, folder_of(path)), patience_asked(), read)
}

/// What the disk says of one file that a draft or a message holds. The three answers are told apart because they ask for three things: a file that is `Gone` is let go of (the person took it away), a file that
/// is `There` is kept as it is, and a file whose folder did not answer is `Silent`: it is neither known to be there nor known to be gone, so it is no reason to drop what the person put in a draft, and nothing waits for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// A plain file: its size in bytes and when it was last changed, in seconds since 1970 (0 where the system says none).
    There { size: u64, modified: u64 },
    /// The disk answered, and no plain file lies at the path.
    Gone,
    /// The disk did not answer within the time, or a question that was asked of its folder before has not come back yet.
    Silent,
}

/// What `read` says of the file at `path` (its size and its time, or none where no plain file lies there), asked on a thread of the disk's own under the folder that holds the path (`looked_in`) and waited
/// for `patience`: `patience()` for what a frame or a key asks, `patience_asked()` for what a press asks.
pub fn seen_in(kind: &str, path: &Path, patience: Duration, read: impl FnOnce() -> Option<(u64, u64)> + Send + 'static) -> Seen {
    match within(&place_of(kind, folder_of(path)), patience, read) {
        Some(Some((size, modified))) => Seen::There { size, modified },
        Some(None) => Seen::Gone,
        None => Seen::Silent,
    }
}

/// The stand-in for a folder on a mount that never answers, for a test: a question that is out for `place` and does not come back until the sender that is given back is used or dropped. The folder itself is a real
/// one that could be read at once, so a look that reads it all the same (as it did) is the one that fails.
#[cfg(any(test, test_support))]
pub fn hold_out(place: &Path) -> mpsc::Sender<()> {
    let (release, held) = mpsc::channel::<()>();
    assert_eq!(within(place, crate::testkit::slack_for(Duration::from_millis(20)), move || held.recv().is_ok()), None, "the question stands out");
    release
}

/// Waits, for at most five seconds (longer on a slow runner), until `place` has been let go by the question that was out for it.
#[cfg(any(test, test_support))]
pub fn until_back(place: &Path) {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while within(place, crate::testkit::slack_for(Duration::from_millis(200)), || ()).is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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
    fn the_folders_of_a_layout_are_asked_as_one_question_and_none_is_told_gone_while_the_disk_does_not_answer() {
        let outer = crate::testkit::scratch::fresh("dirs-among");
        let (there, gone) = (outer.join("there"), outer.join("gone"));
        std::fs::create_dir_all(&there).unwrap();
        let paths = vec![there.clone(), gone.clone()];
        assert_eq!(dirs_among("layout", &paths), Some(vec![true, false]), "the folder that is there is, and the one that is not is gone");
        assert_eq!(dirs_among("layout", &[]), None, "no folder, no question");
        let place = place_of("layout", &outer);
        let release = hold_out(&place);
        assert_eq!(dirs_among("layout", &paths), None, "a disk that does not answer tells none of them gone, and nothing waits for it");
        assert_eq!(is_dir_in("layout", &gone), None, "and one folder of it asked alone is turned away the same way");
        assert_eq!(dirs_among("other", &paths), Some(vec![true, false]), "a look of another kind is not turned away by it");
        release.send(()).unwrap();
        until_back(&place);
        assert_eq!(dirs_among("layout", &paths), Some(vec![true, false]), "it is asked again once the question has come back");
    }

    #[test]
    fn a_file_that_the_disk_says_is_not_there_is_gone_and_one_that_it_does_not_answer_for_is_silent() {
        let folder = place("seen");
        let file = folder.join("note.md");
        let time = crate::testkit::slack_for(Duration::from_secs(2));
        assert_eq!(seen_in("seen", &file, time, || Some((7, 9))), Seen::There { size: 7, modified: 9 }, "a file that the disk shows is there, as it is");
        assert_eq!(seen_in("seen", &file, time, || None), Seen::Gone, "an answer that no file lies there is a file that is gone");
        let release = hold_out(&place_of("seen", &folder));
        // The read would say that no file lies there (a disk that is gone says so to a reader that does not wait for it): that is not what the folder said.
        assert_eq!(seen_in("seen", &file, time, || None), Seen::Silent, "a folder that does not answer has not lost the file");
        release.send(()).unwrap();
        until_back(&place_of("seen", &folder));
        assert_eq!(seen_in("seen", &file, time, || Some((7, 9))), Seen::There { size: 7, modified: 9 }, "and the file is seen again as soon as the folder has answered");
    }

    #[test]
    fn the_files_of_a_folder_that_does_not_answer_are_turned_away_at_once_and_the_files_of_other_folders_are_asked_beside_it() {
        let (stuck, fine) = (place("seen-stuck"), place("seen-fine"));
        let release = hold_out(&place_of("seen", &stuck));
        let asked = Arc::new(AtomicUsize::new(0));
        let time = crate::testkit::slack_for(Duration::from_secs(5));
        let began = Instant::now();
        for n in 0..50 {
            let counted = asked.clone();
            let seen = seen_in("seen", &stuck.join(format!("file-{n}.png")), time, move || {
                counted.fetch_add(1, Ordering::SeqCst);
                None
            });
            assert_eq!(seen, Seen::Silent, "the file {n} of a folder that does not answer");
        }
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "fifty files of one folder were not waited for one by one");
        assert_eq!(asked.load(Ordering::SeqCst), 0, "and none of them was asked: the question that is out for the folder is the only one");
        assert_eq!(seen_in("seen", &fine.join("a.png"), time, || Some((1, 2))), Seen::There { size: 1, modified: 2 }, "a file of another folder is seen beside it");
        release.send(()).unwrap();
        until_back(&place_of("seen", &stuck));
    }

    #[test]
    fn what_a_person_asks_for_by_hand_is_asked_the_same_way_and_says_none_where_the_folder_does_not_answer() {
        let folder = place("by-hand");
        let file = folder.join("pick.png");
        assert_eq!(asked_in("pick", &file, || 5), Some(5));
        let release = hold_out(&place_of("pick", &folder));
        let began = Instant::now();
        assert_eq!(asked_in("pick", &file, || 6), None, "a folder that does not answer says none, and the pick goes on without it");
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "and nothing waited for it");
        release.send(()).unwrap();
        until_back(&place_of("pick", &folder));
        assert_eq!(asked_in("pick", &file, || 7), Some(7), "the file is asked for again once the folder has answered");
        assert!(patience_asked() >= patience(), "a press waits at least as long as a frame does");
    }

    #[test]
    fn a_folder_that_answers_in_time_gives_its_answer_and_is_asked_again_next_time() {
        let here = place("answers");
        assert_eq!(within(&here, crate::testkit::slack_for(Duration::from_secs(2)), || 7), Some(7));
        assert!(!not_answering_after(&here, Duration::ZERO), "it came back");
        assert_eq!(within(&here, crate::testkit::slack_for(Duration::from_secs(2)), || 8), Some(8));
    }

    #[test]
    fn a_folder_that_has_answered_is_free_at_the_moment_the_answer_is_heard() {
        // The window asks the same folder again at its next frame: the one that was told the answer must never find the folder still out, whichever thread gets on first.
        let here = place("again-at-once");
        for n in 0..500usize {
            assert_eq!(within(&here, crate::testkit::slack_for(Duration::from_secs(5)), move || n), Some(n), "the question {n} was refused: the folder was still out");
        }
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

    #[test]
    fn questions_that_come_one_after_another_are_answered_by_a_few_threads_that_are_kept() {
        // Counted in the threads that these questions made, and not in the threads that answered: the tests that run beside this one leave threads of the same pool waiting, and any of them may answer.
        let before = MADE_HERE.with(std::cell::Cell::get);
        for n in 0..200usize {
            assert_eq!(within(&place(&format!("burst-{n}")), crate::testkit::slack_for(Duration::from_secs(5)), move || n), Some(n));
        }
        let made = MADE_HERE.with(std::cell::Cell::get) - before;
        assert!(made <= 40, "two hundred questions in a row made {made} threads: a thread is made for each");
    }

    #[test]
    fn a_folder_that_does_not_answer_holds_one_thread_and_the_questions_for_other_folders_are_answered_beside_it() {
        let stuck = place("holds-a-thread");
        let (release, held) = mpsc::channel::<()>();
        assert_eq!(within(&stuck, crate::testkit::slack_for(Duration::from_millis(30)), move || held.recv().is_ok()), None);
        for n in 0..5usize {
            let began = Instant::now();
            assert_eq!(within(&place(&format!("beside-{n}")), crate::testkit::slack_for(Duration::from_secs(5)), move || n), Some(n), "another folder is answered");
            assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "and not after the one that does not answer");
        }
        release.send(()).unwrap();
        until_it_has_come_back(&stuck);
    }

    #[test]
    fn as_many_questions_can_be_out_at_once_as_there_are_folders_asked() {
        // Each question waits for all the others to be out: a pool of fewer threads than questions would never let them end.
        let folders = 24;
        let together = Arc::new(std::sync::Barrier::new(folders));
        let askers: Vec<_> = (0..folders)
            .map(|n| {
                let together = together.clone();
                std::thread::spawn(move || {
                    within(&place(&format!("together-{n}")), crate::testkit::slack_for(Duration::from_secs(10)), move || {
                        together.wait();
                        n
                    })
                })
            })
            .collect();
        for (n, asker) in askers.into_iter().enumerate() {
            assert_eq!(asker.join().unwrap(), Some(n), "every folder answered, so each had a thread while the others were out");
        }
    }
}
