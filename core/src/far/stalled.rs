//! What the far end does when a folder of its disk does not answer.
//!
//! A folder on a mount that has stopped answering holds every program that asks it something until the system gives up, which takes half a minute and more. The far end answers each question on a thread of its
//! own (`serve_in`) and the window asks again whenever its patience is gone, so such a folder used to hold one more thread at every try. With eight held, the next question was answered on the thread that
//! reads the questions, and from then on nothing else was heard: no other Project, no `Home`, until the system let go.
//!
//! The questions that read one folder (which project it is in, what it holds, its branch) are asked here the way the window asks its own disk (`stuck_disk`): the read is made on a thread that the disk keeps and
//! is waited for a moment, and a folder that has a read out is not read a second time, so it holds one thread and no more. What it says after the moment is kept for the next question of the same folder, so that
//! a folder that is slow and no more than that is read once and answered at the next try, and not read again and again without a word. The one question that names files (`Question::Gone`) is the exception:
//! it is read as of the moment it is asked (`answer_now`), and what a late read says is kept for no one, as the next question may name other files.
//!
//! The answer that goes back is the one of the question that was asked. It is given the question's own number by `serve_in`, after this has answered, and what is kept has no number at all: a late answer is told once to
//! the next question about the same folder and the same thing, never to another folder, and never under the number of the question that was let go of.

use super::Told;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// What the far end says of a folder that did not answer in time. The window shows it as it is where it shows why files did not load, and asks again.
pub(super) const NOT_ANSWERING: &str = "That folder is not answering.";

/// How long what a folder said, after the question that asked it had been let go of, is kept for the next question about it: the window looks again about every second and a half, and
/// an answer that is older than this is no news.
const KEPT_FOR: Duration = Duration::from_secs(10);

/// How many answers are kept at the most, over all folders.
const KEPT_MOST: usize = 64;

/// The questions that read one folder, each asked under a place of its own (`stuck_disk::place_of`): a folder that has not answered one of them is still asked the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Ask {
    /// Which project a folder is in, for the header of a pane (`Question::Project`).
    Project,
    /// Which project a folder is in, for the files (`Question::Root`).
    Root,
    /// What a folder holds (`Question::List`).
    List,
    /// The branch of a project (`Question::Branch`).
    Branch,
    /// Which of the files of a project that a window names are not on the disk (`Question::Gone`). It is read as the others are, but only what it says now is of use (`answer_now`).
    Gone,
}

impl Ask {
    /// The name of the place that the question is asked under: a name, and no path that is ever opened.
    fn kind(self) -> &'static str {
        match self {
            Ask::Project => "far_project",
            Ask::Root => "far_root",
            Ask::List => "far_list",
            Ask::Branch => "far_branch",
            Ask::Gone => "far_gone",
        }
    }
}

/// The place that `ask` about `dir` is asked under.
pub(super) fn place(ask: Ask, dir: &str) -> PathBuf {
    crate::stuck_disk::place_of(ask.kind(), Path::new(dir))
}

/// How long the far end waits for a folder: as long as a press of a person waits for one (`stuck_disk::patience_asked`), and for a listing two seconds more, which is as long as the disk reads a
/// big folder before it leaves the rest out (`disk::list`): a listing that is not back by then is stuck in one call, and is no big folder.
fn patience(ask: Ask, dir: &str) -> Duration {
    #[cfg(any(test, test_support))]
    {
        if let Some(short) = quickly_for(dir) {
            return short;
        }
    }
    let base = crate::stuck_disk::patience_asked();
    if ask == Ask::List { base + Duration::from_secs(2) } else { base }
}

/// What a question was about: the thing asked and the folder, as the window wrote it.
type Key = (Ask, String);

/// What a folder said after the question that asked it had been let go of, and when.
struct Kept {
    at: Instant,
    told: Told,
}

/// The answers that came late, for the next question about the same thing.
#[derive(Default)]
struct Shelf {
    kept: HashMap<Key, Kept>,
}

impl Shelf {
    /// Keeps what `key` said at `at`. A shelf that is full lets go of what is old, and of all of it when nothing is.
    fn keep(&mut self, key: Key, told: Told, at: Instant) {
        if self.kept.len() >= KEPT_MOST && !self.kept.contains_key(&key) {
            self.kept.retain(|_, one| at.saturating_duration_since(one.at) < KEPT_FOR);
            if self.kept.len() >= KEPT_MOST {
                self.kept.clear();
            }
        }
        self.kept.insert(key, Kept { at, told });
    }

    /// What `key` said after its question was let go of, when that is still news at `now`. It is told once: what is taken is no longer kept.
    fn take(&mut self, key: &Key, now: Instant) -> Option<Told> {
        let one = self.kept.remove(key)?;
        (now.saturating_duration_since(one.at) < KEPT_FOR).then_some(one.told)
    }
}

fn shelf() -> MutexGuard<'static, Shelf> {
    static SHELF: OnceLock<Mutex<Shelf>> = OnceLock::new();
    SHELF.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

fn not_answering() -> Told {
    Told { error: Some(NOT_ANSWERING.to_string()), ..Told::default() }
}

/// What the folder `dir` says to `ask`: what `read` tells of it when that comes in time, else what an earlier question about it learned after it had been let go of (while that is news), else that it is not
/// answering. `read` is made on a thread that the disk keeps and is the same for whoever asks, so it says nothing of who did: the number of the question is put on the answer by the caller.
pub(super) fn answer(ask: Ask, dir: &str, read: impl FnOnce() -> Told + Send + 'static) -> Told {
    #[cfg(any(test, test_support))]
    {
        if as_before_for(dir) {
            return read();
        }
    }
    in_time(ask, dir, patience(ask, dir), read)
}

/// `answer`, waiting `patience` for the folder.
fn in_time(ask: Ask, dir: &str, patience: Duration, read: impl FnOnce() -> Told + Send + 'static) -> Told {
    let key = (ask, dir.to_string());
    if let Some(told) = shelf().take(&key, Instant::now()) {
        return told;
    }
    let keeps = key.clone();
    // The read keeps what it says before the place is let go (`stuck_disk::within`), so that a question that comes after a late answer finds it kept, and one that comes while the read is out is turned away.
    let heard = crate::stuck_disk::within(&place(ask, dir), patience, move || {
        let told = read();
        shelf().keep(keeps, told.clone(), Instant::now());
        told
    });
    match heard {
        Some(told) => {
            // It came in time and is told now: it is no news for the next question.
            shelf().kept.remove(&key);
            told
        }
        None => shelf().take(&key, Instant::now()).unwrap_or_else(not_answering),
    }
}

/// What the folder `dir` says to `ask` when only what it says now is of use: which files of it are gone, which a window lets go of for good on the word. `read` is made the way `answer` makes it, on a thread that the disk keeps, waited
/// for a moment, and turned away at once while an earlier question of the same kind is out, so a folder that does not answer holds one thread and no more. What it says after the question was let go of is kept for no one: the next
/// question names the files that are picked then, and what was said of other files at another time is an old word. A folder that did not answer is told so, and the window keeps what it has.
pub(super) fn answer_now(ask: Ask, dir: &str, read: impl FnOnce() -> Told + Send + 'static) -> Told {
    #[cfg(any(test, test_support))]
    {
        if as_before_for(dir) {
            return read();
        }
    }
    now_within(ask, dir, patience(ask, dir), read)
}

/// `answer_now`, waiting `patience` for the folder.
fn now_within(ask: Ask, dir: &str, patience: Duration, read: impl FnOnce() -> Told + Send + 'static) -> Told {
    crate::stuck_disk::within(&place(ask, dir), patience, read).unwrap_or_else(not_answering)
}

#[cfg(any(test, test_support))]
fn shortened() -> MutexGuard<'static, HashMap<String, Duration>> {
    static SHORT: OnceLock<Mutex<HashMap<String, Duration>>> = OnceLock::new();
    SHORT.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(any(test, test_support))]
fn quickly_for(dir: &str) -> Option<Duration> {
    shortened().get(dir).copied()
}

#[cfg(any(test, test_support))]
fn unguarded() -> MutexGuard<'static, std::collections::HashSet<String>> {
    static AS_BEFORE: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    AS_BEFORE.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(any(test, test_support))]
fn as_before_for(dir: &str) -> bool {
    unguarded().contains(dir)
}

/// Tests only: the far end answers about the folder `dir` as it did before this module, on the thread that reads the question and for as long as the disk takes. A test that stalls a folder says it of one that it makes, to show that the
/// stand-in does hold the far end where the program asks the disk: a stall that held nothing would let every test of the guard pass.
#[cfg(any(test, test_support))]
pub fn as_before(dir: &str) {
    unguarded().insert(dir.to_string());
}

/// Tests only: the far end waits `patience` for the folder `dir` and no longer. It is the folder's and no one else's, so the tests that run beside the one that calls it keep the time that a disk that is
/// late on a busy machine is given (`stuck_disk::patience_asked`).
#[cfg(any(test, test_support))]
pub fn quickly(dir: &str, patience: Duration) {
    shortened().insert(dir.to_string(), patience);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::slack_for;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, mpsc};

    fn folder(name: &str) -> String {
        crate::testkit::scratch::fresh(name).to_string_lossy().into_owned()
    }

    fn said(branch: &str) -> Told {
        Told { branch: Some(branch.to_string()), ..Told::default() }
    }

    /// A read that does not come back until the sender is used or dropped, as a call that a mount that has stopped answering does not return.
    fn stuck(then: Told) -> (mpsc::Sender<()>, impl FnOnce() -> Told + Send + 'static) {
        let (open, held) = mpsc::channel::<()>();
        (open, move || {
            let _ = held.recv_timeout(slack_for(Duration::from_secs(30)));
            then
        })
    }

    /// Waits until the answer of a question that was let go of is on the shelf.
    fn until_kept(key: &Key) {
        let until = Instant::now() + slack_for(Duration::from_secs(10));
        while !shelf().kept.contains_key(key) {
            assert!(Instant::now() < until, "the late answer was never kept");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The time that a read that is well is given: a thread that is late on a busy machine is no folder that does not answer.
    fn long() -> Duration {
        slack_for(Duration::from_secs(10))
    }

    const BRIEF: Duration = Duration::from_millis(40);

    #[test]
    fn an_answer_that_comes_in_time_is_told_as_it_is_and_nothing_stays_kept() {
        let dir = folder("stalled-in-time");
        let told = in_time(Ask::Project, &dir, long(), || said("main"));
        assert_eq!(told, said("main"));
        assert!(!shelf().kept.contains_key(&(Ask::Project, dir.clone())), "an answer that was told is no news for the next question");
        let again = in_time(Ask::Project, &dir, long(), || said("next"));
        assert_eq!(again, said("next"), "the next question reads the folder again");
    }

    #[test]
    fn a_folder_that_does_not_answer_in_time_is_told_so_and_its_late_answer_is_told_once_to_the_next_question() {
        let dir = folder("stalled-late");
        let key = (Ask::Project, dir.clone());
        let (open, read) = stuck(said("late"));
        let first = in_time(Ask::Project, &dir, BRIEF, read);
        assert_eq!(first.error.as_deref(), Some(NOT_ANSWERING));
        assert_eq!(first.branch, None, "a folder that did not answer says nothing of its project");
        // The question is let go of. What the disk says after that is kept, and the next question has it without reading the folder again.
        drop(open);
        until_kept(&key);
        let retry = in_time(Ask::Project, &dir, long(), || panic!("the folder was read again for a late answer that was kept"));
        assert_eq!(retry, said("late"));
        assert_eq!(retry.id, 0, "what is kept has no number: the one that asks gives the answer its own");
        let after = in_time(Ask::Project, &dir, long(), || said("fresh"));
        assert_eq!(after, said("fresh"), "a late answer is told once");
    }

    #[test]
    fn a_late_answer_is_told_to_no_other_folder_and_to_no_other_kind_of_question() {
        let (dir, beside) = (folder("stalled-own"), folder("stalled-beside"));
        let key = (Ask::Project, dir.clone());
        let (open, read) = stuck(said("mine"));
        assert!(in_time(Ask::Project, &dir, BRIEF, read).error.is_some());
        drop(open);
        until_kept(&key);
        let other_folder = in_time(Ask::Project, &beside, long(), || said("beside"));
        assert_eq!(other_folder, said("beside"), "a folder that was asked is asked, whatever another one said late");
        let other_question = in_time(Ask::Branch, &dir, long(), || said("branch of it"));
        assert_eq!(other_question, said("branch of it"), "what a folder said to one question is no answer to another");
        let mine = in_time(Ask::Project, &dir, long(), || panic!("the kept answer was not told"));
        assert_eq!(mine, said("mine"), "and it is still kept for the question it answers");
    }

    #[test]
    fn a_late_answer_that_is_old_is_no_news_and_one_that_was_taken_is_not_kept() {
        let key = (Ask::Project, "/srv/old".to_string());
        let (mut shelf, at) = (Shelf::default(), Instant::now());
        shelf.keep(key.clone(), said("old"), at);
        assert_eq!(shelf.take(&key, at + KEPT_FOR - Duration::from_secs(1)), Some(said("old")));
        assert_eq!(shelf.take(&key, at), None, "what was taken is not kept");
        shelf.keep(key.clone(), said("old"), at);
        assert_eq!(shelf.take(&key, at + KEPT_FOR + Duration::from_secs(1)), None, "an answer that is older than the news is let go of");
        assert!(shelf.kept.is_empty());
    }

    #[test]
    fn at_most_so_many_late_answers_are_kept_and_the_old_ones_go_first() {
        let (mut shelf, at) = (Shelf::default(), Instant::now());
        for number in 0..KEPT_MOST {
            shelf.keep((Ask::Branch, format!("/srv/{number}")), said("x"), at);
        }
        assert_eq!(shelf.kept.len(), KEPT_MOST);
        // A new answer, when every kept one is old, takes the old ones' place; when none is, the shelf starts again.
        shelf.keep((Ask::Branch, "/srv/new".to_string()), said("y"), at + KEPT_FOR + Duration::from_secs(1));
        assert_eq!(shelf.kept.len(), 1, "what was old is let go of");
        for number in 0..KEPT_MOST * 2 {
            shelf.keep((Ask::Branch, format!("/srv/again/{number}")), said("z"), at + KEPT_FOR + Duration::from_secs(1));
        }
        assert!(shelf.kept.len() <= KEPT_MOST, "the shelf holds {}", shelf.kept.len());
    }

    #[test]
    fn a_folder_that_has_a_read_out_is_not_read_again_however_often_it_is_asked_and_is_told_so_at_once() {
        let dir = folder("stalled-once");
        let reads = Arc::new(AtomicUsize::new(0));
        let (open, read) = stuck(said("late"));
        let counted = reads.clone();
        let first = in_time(Ask::List, &dir, BRIEF, move || {
            counted.fetch_add(1, Ordering::SeqCst);
            read()
        });
        assert_eq!(first.error.as_deref(), Some(NOT_ANSWERING));
        // The read is out: the questions that come while it is are turned away, whatever time they were given, and none of them reads the folder.
        let began = Instant::now();
        for _ in 0..20 {
            let counted = reads.clone();
            let told = in_time(Ask::List, &dir, slack_for(Duration::from_secs(20)), move || {
                counted.fetch_add(1, Ordering::SeqCst);
                said("never")
            });
            assert_eq!(told.error.as_deref(), Some(NOT_ANSWERING));
        }
        assert!(began.elapsed() < slack_for(Duration::from_secs(10)), "twenty questions of a folder that does not answer waited for it");
        // The first read may not have begun yet on a machine that is busy: the count is of what began.
        let until = Instant::now() + slack_for(Duration::from_secs(10));
        while reads.load(Ordering::SeqCst) == 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(reads.load(Ordering::SeqCst), 1, "the folder was read once");
        drop(open);
    }

    #[test]
    fn what_is_asked_as_of_now_is_read_again_and_what_a_late_read_says_is_told_to_no_one() {
        let dir = folder("stalled-now");
        let (open, read) = stuck(said("late"));
        let first = now_within(Ask::Gone, &dir, BRIEF, read);
        assert_eq!(first.error.as_deref(), Some(NOT_ANSWERING));
        // The read is out: a question that comes while it is is turned away at once, and nothing reads the folder for it.
        let turned_away = now_within(Ask::Gone, &dir, long(), || panic!("the folder was read while a read of it was out"));
        assert_eq!(turned_away.error.as_deref(), Some(NOT_ANSWERING));
        // The read comes back late. What it said is kept for no one, as the next question may name other files: it is read from the folder as it is then.
        drop(open);
        crate::stuck_disk::until_back(&place(Ask::Gone, &dir));
        assert!(!shelf().kept.contains_key(&(Ask::Gone, dir.clone())), "what a late read of this kind says is not kept");
        let next = now_within(Ask::Gone, &dir, long(), || said("fresh"));
        assert_eq!(next, said("fresh"), "a late answer is told to no question");
    }
}
