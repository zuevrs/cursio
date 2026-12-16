//! The files of a project, read for the two places that look through them: the search of the Files panel and the one search. They ask in one way (`read_files_later`), keep one record of a read that
//! did not come back with a list (`IndexFailure`), and the one search is told by one rule how far its list is (`held`), so that in both places a project whose files are still on their way, one whose
//! files could not be read and one that has none are three different things, and a word that a list that is not whole has no file for is never said to match nothing.

use super::*;
use crate::palette::FilesRead;
use gpui_kit::BackgroundExecutor;

/// How long a read that failed is believed before the next key, or the next time the search is made again, asks once more: a Computer that did not answer is not asked at every letter, and is not left
/// alone for good either.
pub(super) const RETRY_AFTER: Duration = Duration::from_secs(5);

/// What a read of the files of a project came to: the list, or why there is none.
pub(super) type Listed = Result<Vec<String>, String>;

/// A read of the files of a project that did not come back with a list. What is known of the project stays what it was; this is what the places that look through its files say in place of "no file".
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct IndexFailure {
    pub(super) root: PathBuf,
    /// What the Computer said, as it is said to a person.
    pub(super) why: String,
    /// When it failed, on the window's clock.
    pub(super) at: Instant,
}

impl IndexFailure {
    /// A read of `root` that fails now.
    pub(super) fn now(root: PathBuf, why: String) -> IndexFailure {
        IndexFailure { root, why, at: widgets::now() }
    }

    /// Whether it is time to ask again.
    pub(super) fn is_due(&self) -> bool {
        widgets::now().saturating_duration_since(self.at) >= RETRY_AFTER
    }
}

/// The files of `root`, read here or on the Computer that `far` stands for. Not for the thread of the window: a Computer may be a long time in answering.
fn read_files(far: Option<&Far>, root: &Path) -> Listed {
    match far {
        Some(far) => match far.ask(Question::Index { root: far::text_of(root) }) {
            Ok(told) => Ok(told.files),
            Err(why) => Err(far::explained(&why, far.host())),
        },
        None => Ok(files::index(root)),
    }
}

/// `read_files`, out of the way of the window (`read_later`): it may never end, and the window is not waiting on it. The code that asks keeps the task that waits for it, and lets the task go with
/// whatever it was asked for, so that what the read finds then lands on nothing.
pub(super) async fn read_files_later(executor: &BackgroundExecutor, far: Option<Arc<Far>>, root: PathBuf) -> Listed {
    #[cfg(test)]
    if let Some(answer) = scripted::ask(&root) {
        return match answer.await {
            Ok(answer) => answer,
            Err(_) => std::future::pending().await,
        };
    }
    crate::read_later::off_the_window(executor, move || read_files(far.as_deref(), &root)).await
}

/// What the readers of the files of ONE project have, for the one search to be told of it (`held`).
pub(super) struct Facts<'a> {
    /// The Files panel's list of the project, whole or not.
    pub(super) card: Option<&'a FilesIndex>,
    /// The list that the one search read for itself.
    pub(super) own: Option<&'a FilesIndex>,
    /// Whether `own` is old enough to be read again.
    pub(super) own_old: bool,
    /// The latest read of the project that did not come back with a list, whichever place made it.
    pub(super) failed: Option<&'a IndexFailure>,
    /// Whether a read of the project is on its way, whichever place made it.
    pub(super) reading: bool,
}

/// What the one search is given of the files, and whether a read is to be begun for it now.
pub(super) struct Held {
    pub(super) files: Arc<Vec<String>>,
    pub(super) read: FilesRead,
    pub(super) ask: bool,
}

/// What the one search is to say of the files of the project and be given of them. A list that was read whole is the answer, the Files panel's or else the one that this search read: a failure
/// that came after it was a refresh that lost nothing, and one that came before it is mended. Without one, what is known is what the tree has read, which is not the project: the search is told
/// that the rest is on its way, or why it did not come, and a failure stays in sight until a list has come or the person asks again, however many times it is asked for in the meantime. A read
/// is begun when none is on its way and there is no failure, or the failure is old enough to ask again.
pub(super) fn held(facts: &Facts) -> Held {
    if let Some(card) = facts.card.filter(|card| !card.partial) {
        return Held { files: card.files.clone(), read: FilesRead::Whole, ask: false };
    }
    if let Some(own) = facts.own {
        let due = facts.failed.is_none_or(IndexFailure::is_due);
        return Held { files: own.files.clone(), read: FilesRead::Whole, ask: facts.own_old && !facts.reading && due };
    }
    let files = facts.card.map_or_else(|| Arc::new(Vec::new()), |card| card.files.clone());
    match facts.failed {
        Some(failed) => Held { files, read: FilesRead::Failed(failed.why.clone()), ask: !facts.reading && failed.is_due() },
        None => Held { files, read: FilesRead::Reading, ask: !facts.reading },
    }
}

impl FilesPanel {
    /// The file that the keys were moved to, when they were moved off the best match: a search that is made again over a longer list leaves them on it (`pick_name`).
    fn picked_name(&self) -> Option<String> {
        let index = self.index.as_ref()?;
        let at = *self.found.get(self.pick).filter(|_| self.pick > 0)?;
        index.files.get(at).cloned()
    }

    /// Puts the keys back on `name`, when the list that was found holds it.
    fn pick_name(&mut self, name: Option<String>) {
        let (Some(name), Some(index)) = (name, self.index.as_ref()) else { return };
        if let Some(at) = self.found.iter().position(|at| index.files.get(*at) == Some(&name)) {
            self.pick = at;
        }
    }
}

impl Workspace {
    /// The read of the files that the Files panel asked for came back. A list is the project's whole; why there is none is kept and said, and what was known stays what it was: the files of the
    /// folders that the tree has read, among which what is typed is looked for in the meantime.
    pub(super) fn index_read(&mut self, root: PathBuf, listed: Listed, cx: &mut Context<Self>) {
        self.files.reading = None;
        self.files.reading_slow = None;
        // The panel follows another project than the one that was read: what came is not for it (a project that is left lets its read go, so this is the second lock on the same door).
        if self.files.tree.as_ref().is_none_or(|tree| tree.root() != root) {
            return;
        }
        let kept = self.files.picked_name();
        match listed {
            Ok(files) => {
                self.forget_files_failure(&root);
                self.files.index = Some(FilesIndex { root, files: Arc::new(files), at: Instant::now(), partial: false });
            }
            Err(why) => self.files.index_failed = Some(IndexFailure::now(root, why)),
        }
        let query = self.files_query(cx);
        self.search_now(&query);
        self.files.pick_name(kept);
        // The one search borrows this list while it reads (`goto_files`) and starts no read of its own: it is told what came, a list or why not.
        self.refresh_palette(cx);
        cx.notify();
    }

    /// The Files panel's read of the files that failed is made again when its time is up, for a search that is open, so that a Computer that came back is listed without a key. The failure stays in
    /// sight meanwhile: only a list, or the person's `Try again`, takes it away.
    pub(super) fn index_retry_if_due(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else { return };
        let due = self.files.index_failed.as_ref().is_some_and(|failed| failed.root == root && failed.is_due());
        if due && self.files.reading.is_none() && !self.files_query(cx).is_empty() {
            self.read_index(root, cx);
        }
    }

    /// What was told of a read of the files of `root` that failed is let go of, in both places that read them.
    pub(super) fn forget_files_failure(&mut self, root: &Path) {
        if self.files.index_failed.as_ref().is_some_and(|failed| failed.root == root) {
            self.files.index_failed = None;
        }
        self.goto_forget_failure(root);
    }
}

/// The reads of the files that a test of the window answers itself: no disk and no Computer is touched, and each read waits until the test says what it came to, so that the order in which the reads
/// end, and what they end in (a list, or why there is none), are the test's. A read that the window let go of is not there to hear its answer.
#[cfg(test)]
pub(super) mod scripted {
    use futures::channel::oneshot;
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    type Answer = Result<Vec<String>, String>;

    struct Asked {
        root: PathBuf,
        answer: Option<oneshot::Sender<Answer>>,
    }

    thread_local! {
        static READS: RefCell<Option<Vec<Asked>>> = const { RefCell::new(None) };
    }

    /// A read of the files of `root` is asked for: with the script on, what the read waits for; with it off, nothing.
    pub(super) fn ask(root: &Path) -> Option<oneshot::Receiver<Answer>> {
        READS.with(|reads| {
            let mut reads = reads.borrow_mut();
            let asked = reads.as_mut()?;
            let (tx, rx) = oneshot::channel();
            asked.push(Asked { root: root.to_path_buf(), answer: Some(tx) });
            Some(rx)
        })
    }

    /// The reads that were asked for since `reads` was called.
    pub(in crate::workspace) struct Reads(());

    /// From now on every read of the files that a window asks for on this thread waits for the test, until the value that is given back is dropped.
    #[must_use]
    pub(in crate::workspace) fn reads() -> Reads {
        READS.with(|reads| *reads.borrow_mut() = Some(Vec::new()));
        Reads(())
    }

    impl Reads {
        /// How many reads were asked for.
        pub(in crate::workspace) fn asked(&self) -> usize {
            READS.with(|reads| reads.borrow().as_ref().map_or(0, Vec::len))
        }

        /// The project that read number `nth` (from 0) was asked for.
        pub(in crate::workspace) fn root_of(&self, nth: usize) -> PathBuf {
            READS.with(|reads| reads.borrow().as_ref().and_then(|asked| asked.get(nth)).map(|asked| asked.root.clone())).expect("that read was asked for")
        }

        /// Read number `nth` comes to `answer`. False when the window is not there to hear it: it let the read go, or the read was answered already.
        pub(in crate::workspace) fn answer(&self, nth: usize, answer: Answer) -> bool {
            READS.with(|reads| {
                let mut reads = reads.borrow_mut();
                let sender = reads.as_mut().and_then(|asked| asked.get_mut(nth)).and_then(|asked| asked.answer.take());
                sender.is_some_and(|sender| sender.send(answer).is_ok())
            })
        }

        /// How many of the reads are still waited for by the window.
        pub(in crate::workspace) fn waited_for(&self) -> usize {
            READS.with(|reads| {
                reads.borrow().as_ref().map_or(0, |asked| asked.iter().filter(|asked| asked.answer.as_ref().is_some_and(|sender| !sender.is_canceled())).count())
            })
        }
    }

    impl Drop for Reads {
        fn drop(&mut self) {
            READS.with(|reads| *reads.borrow_mut() = None);
        }
    }
}

#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod computer_tests;
