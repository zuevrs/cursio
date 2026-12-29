//! The layout file is written off the thread that draws the window (b1626). A save of the layout waits for the disk to have the new file
//! (`File::sync_all`) and for a rename that a virus scanner may hold up, and on a computer with a scanner that is most of a second in which
//! the window stood still. The window hands its layout over (`hand_over`) and goes on; one thread writes, and what it writes is the newest
//! that was handed over: a layout that a newer one took the place of before the thread came to it is never written, so a burst of changes
//! is one write and not as many.
//!
//! Every write of the layout is made by that one thread, in the order the layouts were handed over: the save that waits for the disk
//! (`write_and_wait`, for the end of the program) is handed over like the rest and waited for, so that an older layout is never written after
//! a newer one.
//!
//! `atomic_file::write_quick` is for a file that is written on the window's own thread, or many times a second, or that is made again by
//! whatever comes next: it does not wait for the disk, and a power cut may leave the file empty or as it was before. The layout is the
//! person's tabs and nothing makes it again, so it must be whole after a power cut. It keeps its wait for the disk (`File::sync_all` and the
//! rename), and what changes is the thread that waits.

use super::State;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// Why a write did not go through, to be told again as the error that it was.
type Failure = (io::ErrorKind, String);

/// What a write is: the save of the layout for the window, a stand-in for a test.
type WriteFile = Box<dyn Fn(&Path, &State) -> io::Result<()> + Send + Sync>;

/// What waits for the thread, what it is writing, and what it could not write.
#[derive(Default)]
struct Queue {
    /// The newest layout handed over for each file that the thread has not begun to write: a newer one takes the place of an older one.
    waiting: HashMap<PathBuf, State>,
    /// Whether the thread is in the middle of a write.
    writing: bool,
    /// The files whose last write did not go through, until another layout is handed over for them.
    failed: HashMap<PathBuf, Failure>,
    /// The files whose failure the window has been told of (`failure_to_tell`), until a write of them goes through.
    told: HashSet<PathBuf>,
    /// The writer is not wanted any more (one that a test made): its thread ends when nothing waits.
    closed: bool,
}

struct Shared {
    queue: Mutex<Queue>,
    /// Told when something waits or the writer is closed.
    work: Condvar,
    /// Told when nothing waits and nothing is being written.
    idle: Condvar,
    write: WriteFile,
}

pub(super) struct Writer {
    shared: Arc<Shared>,
    /// Whether the thread could be made. Where it could not (no room for one more), the caller writes, as it did before there was a thread.
    threaded: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Writer {
    pub(super) fn new(write: impl Fn(&Path, &State) -> io::Result<()> + Send + Sync + 'static) -> Writer {
        let shared = Arc::new(Shared { queue: Mutex::default(), work: Condvar::new(), idle: Condvar::new(), write: Box::new(write) });
        let thread = Arc::clone(&shared);
        let threaded = std::thread::Builder::new().name("layout writer".into()).spawn(move || run(&thread)).is_ok();
        Writer { shared, threaded }
    }

    /// Gives `state` to be written to the file at `path` and goes on at once. A layout that waits for the same file is the older, and is
    /// not written.
    pub(super) fn hand_over(&self, path: PathBuf, state: State) {
        let mut queue = lock(&self.shared.queue);
        queue.failed.remove(&path);
        if !self.threaded {
            drop(queue);
            match (self.shared.write)(&path, &state) {
                Ok(()) => {
                    lock(&self.shared.queue).told.remove(&path);
                }
                Err(error) => {
                    lock(&self.shared.queue).failed.insert(path, (error.kind(), error.to_string()));
                }
            }
            return;
        }
        queue.waiting.insert(path, state);
        self.shared.work.notify_one();
    }

    /// `hand_over`, and waits for the disk as long as it takes: what the caller goes on to (the end of the program) needs the file written. The
    /// answer is that of the write of this layout, which nothing newer was handed over to take the place of while the caller waited.
    pub(super) fn write_and_wait(&self, path: PathBuf, state: State) -> io::Result<()> {
        self.hand_over(path.clone(), state);
        self.wait_for(None);
        match lock(&self.shared.queue).failed.get(&path) {
            Some((kind, words)) => Err(io::Error::new(*kind, words.clone())),
            None => Ok(()),
        }
    }

    /// Waits until what was handed over is written or has failed, for `limit` at most. Whether it is.
    pub(super) fn wait(&self, limit: Duration) -> bool {
        self.wait_for(Some(limit))
    }

    fn wait_for(&self, limit: Option<Duration>) -> bool {
        // A limit that is past the end of time is no limit.
        let deadline = limit.and_then(|limit| Instant::now().checked_add(limit));
        let mut queue = lock(&self.shared.queue);
        while !queue.waiting.is_empty() || queue.writing {
            queue = match deadline {
                Some(deadline) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return false;
                    }
                    self.shared.idle.wait_timeout(queue, left).unwrap_or_else(|e| e.into_inner()).0
                }
                None => self.shared.idle.wait(queue).unwrap_or_else(|e| e.into_inner()),
            };
        }
        true
    }

    /// Whether the last write of the file at `path` did not go through (until another layout is handed over for it).
    pub(super) fn failed(&self, path: &Path) -> bool {
        lock(&self.shared.queue).failed.contains_key(path)
    }

    /// The failure of the last write of the file at `path` the first time it is asked for after the write failed, and nothing after that until a
    /// write of the file has gone through and another has failed: the window tells the person once that the tabs are not being kept, and not at
    /// every change that fails the same way.
    pub(super) fn failure_to_tell(&self, path: &Path) -> Option<Failure> {
        let mut queue = lock(&self.shared.queue);
        let failure = queue.failed.get(path)?.clone();
        queue.told.insert(path.to_path_buf()).then_some(failure)
    }

    /// The pane in front of the layout that waits to be written to `path`, for a test to know that a layout has been handed over.
    #[cfg(any(test, test_support))]
    pub(super) fn waiting_in_front(&self, path: &Path) -> Option<usize> {
        lock(&self.shared.queue).waiting.get(path).map(|state| state.active)
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        lock(&self.shared.queue).closed = true;
        self.shared.work.notify_all();
    }
}

fn run(shared: &Shared) {
    let mut queue = lock(&shared.queue);
    loop {
        let Some(path) = queue.waiting.keys().next().cloned() else {
            if queue.closed {
                return;
            }
            shared.idle.notify_all();
            queue = shared.work.wait(queue).unwrap_or_else(|e| e.into_inner());
            continue;
        };
        let Some(state) = queue.waiting.remove(&path) else { continue };
        queue.writing = true;
        drop(queue);
        // A write that panics is a write that did not go through: the thread stays, and the next layout is written.
        let wrote = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (shared.write)(&path, &state)));
        queue = lock(&shared.queue);
        queue.writing = false;
        match wrote {
            Ok(Ok(())) => {
                queue.told.remove(&path);
            }
            Ok(Err(error)) => {
                queue.failed.insert(path, (error.kind(), error.to_string()));
            }
            Err(_) => {
                queue.failed.insert(path, (io::ErrorKind::Other, "the write of the layout stopped in the middle".to_string()));
            }
        }
    }
}

/// The writer of the window's layout, which is made by the first layout that is handed over and not before.
static WRITER: OnceLock<Writer> = OnceLock::new();

fn writer() -> &'static Writer {
    WRITER.get_or_init(|| {
        Writer::new(|path, state| {
            let _alone = exclusive();
            state.save_to(path)
        })
    })
}

pub(super) fn hand_over(path: PathBuf, state: State) {
    writer().hand_over(path, state);
}

pub(super) fn write_and_wait(path: PathBuf, state: State) -> io::Result<()> {
    writer().write_and_wait(path, state)
}

/// Waits for what was handed over, for `limit` at most. Nothing was handed over, and nothing is waited for, where there is no writer yet.
pub(super) fn wait(limit: Duration) -> bool {
    WRITER.get().is_none_or(|writer| writer.wait(limit))
}

pub(super) fn failed(path: &Path) -> bool {
    WRITER.get().is_some_and(|writer| writer.failed(path))
}

/// `Writer::failure_to_tell` for the window's writer, as the words that go after a colon (`the disk is full`).
pub(super) fn failure_to_tell(path: &Path) -> Option<String> {
    WRITER.get().and_then(|writer| writer.failure_to_tell(path)).map(|(kind, said)| failure_words(kind, &said))
}

#[cfg(any(test, test_support))]
pub(super) fn failure_words_for_test(kind: io::ErrorKind, said: &str) -> String {
    failure_words(kind, said)
}

/// What a failed write comes to in words that go after a colon: the cause that a person can mend where the kind of failure says it (a full disk,
/// a disk that is read-only, a folder that is shut), else what the system said without its number, in lower case.
fn failure_words(kind: io::ErrorKind, said: &str) -> String {
    use io::ErrorKind::{PermissionDenied, ReadOnlyFilesystem, StorageFull};
    if matches!(kind, StorageFull | ReadOnlyFilesystem | PermissionDenied) {
        return crate::io_words::why(&io::Error::from(kind));
    }
    let said = said.split(" (os error").next().unwrap_or(said).trim();
    let mut chars = said.chars();
    chars.next().map(|first| first.to_lowercase().chain(chars).collect()).unwrap_or_default()
}

/// Held by whoever reads the layout file and writes it again: the writer thread for each layout, and the wake map. Two of them at once
/// would put the older layout over the newer, the one that read the file before the other took its place.
pub(super) fn exclusive() -> MutexGuard<'static, ()> {
    static WRITING: Mutex<()> = Mutex::new(());
    lock(&WRITING)
}
