//! The files of a folder that the Threads which work in it offer for their `@`, read once for all of them. Each Thread read its own list of up to half a million paths (some twenty-five megabytes of text for a
//! project of three hundred thousand files, and a walk of the disk for each), so three panes in one project held three lists and made three walks. What a walk found is kept here by its folder, held weakly:
//! the Threads that use it hold it (their `index` and `mentions.folders`), so a list that none of them uses any more is let go. A Thread that wants the files of a folder takes a list that another read lately,
//! or waits for the walk that another has begun and is told when it ends, or walks the folder itself. All of it is on the thread of the window, which is where the Threads are.

use super::ChatView;
use gpui_kit::WeakEntity;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// What one whole walk of a folder found, as a Thread that takes it holds it.
#[derive(Clone)]
pub(super) struct Read {
    pub files: Arc<Vec<String>>,
    pub folders: Arc<Vec<String>>,
    /// When the walk ended, and how long it took (a long one is not made again as soon as a quick one).
    pub at: Instant,
    pub took: Duration,
}

/// A walk that ended, as it is remembered: the lists weakly, so that they are given back with the last Thread that holds them.
struct Listed {
    files: Weak<Vec<String>>,
    folders: Weak<Vec<String>>,
    at: Instant,
    took: Duration,
}

#[derive(Default)]
struct Registry {
    /// The last whole walk of each folder.
    read: HashMap<PathBuf, Listed>,
    /// The folders that a Thread is walking now, and the Threads that wait for that walk.
    walking: HashMap<PathBuf, Vec<WeakEntity<ChatView>>>,
}

thread_local! {
    static REGISTRY: RefCell<Registry> = RefCell::new(Registry::default());
}

#[cfg(test)]
thread_local! {
    /// How many walks the Threads of a test began (`claim` told a Thread to walk): what a test counts to tell that two Threads of one folder made one.
    pub(super) static WALKS_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What a Thread that wants the files of a folder is to do.
pub(super) enum Claim {
    /// A list that another Thread read lately, and that is not the one this Thread has.
    Take(Read),
    /// Another Thread is walking the folder: this one is told when it ends.
    Wait,
    /// Nobody has the files: this Thread walks the folder, and says so to the others (`published`).
    Walk,
}

/// What `who`, a Thread that wants the files of `root`, is to do. `mine` is the list that the Thread has of the folder, if any: the same list is nothing new, and a Thread that asks again for the files of
/// a folder that it has read (its own is old) is not given the one it has. `fresh` says whether a list that was read at a time, and took so long, is young enough to use.
pub(super) fn claim(root: &Path, who: WeakEntity<ChatView>, mine: Option<&Arc<Vec<String>>>, fresh: impl Fn(Instant, Duration) -> bool) -> Claim {
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        if let Some(listed) = registry.read.get(root)
            && fresh(listed.at, listed.took)
            && let (Some(files), Some(folders)) = (listed.files.upgrade(), listed.folders.upgrade())
            && !mine.is_some_and(|mine| Arc::ptr_eq(mine, &files))
        {
            return Claim::Take(Read { files, folders, at: listed.at, took: listed.took });
        }
        if let Some(waiting) = registry.walking.get_mut(root) {
            waiting.push(who);
            return Claim::Wait;
        }
        registry.walking.insert(root.to_path_buf(), Vec::new());
        #[cfg(test)]
        WALKS_HERE.with(|walks| walks.set(walks.get() + 1));
        Claim::Walk
    })
}

/// The walk of `root` ended with `read`: that is the list that Threads take from now on, and the Threads that waited for it are given back to be told.
pub(super) fn published(root: &Path, read: &Read) -> Vec<WeakEntity<ChatView>> {
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        registry.read.retain(|_, listed| listed.files.strong_count() > 0);
        registry.read.insert(root.to_path_buf(), Listed { files: Arc::downgrade(&read.files), folders: Arc::downgrade(&read.folders), at: read.at, took: read.took });
        registry.walking.remove(root).unwrap_or_default()
    })
}
