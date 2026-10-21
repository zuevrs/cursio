//! A home folder that a test makes for itself, with a project folder in it, so that no test reads the files of the person who runs it.
//! A made home is also the home that every sheet read on this thread finds (`Places::here`) until it is dropped; with none made, a sheet
//! read in a test finds a home that is not there. A test window runs on one thread, so the home is per thread, and a test that makes
//! two homes at once gets the later one.

use super::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};

thread_local! {
    static HOME: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// A person who does not exist, and the folder of a project of theirs; both are removed when this is dropped.
pub(crate) struct TestHome {
    dir: PathBuf,
}

impl TestHome {
    pub(crate) fn new(name: &str) -> TestHome {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("cursio-agent-sheet-{name}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("project")).unwrap();
        // The folder is named by its real path: a link in the path of a temporary folder would make a label of `~` and a path disagree.
        let dir = dir.canonicalize().unwrap();
        HOME.with(|home| *home.borrow_mut() = Some(dir.clone()));
        TestHome { dir }
    }

    pub(crate) fn home(&self) -> &Path {
        &self.dir
    }

    pub(crate) fn path(&self, rel: &str) -> PathBuf {
        self.dir.join(rel)
    }

    /// The folder that a Thread or a pane of the test works in.
    pub(crate) fn project(&self) -> PathBuf {
        self.dir.join("project")
    }

    /// A file of the home, with the folders above it made.
    pub(crate) fn write(&self, rel: &str, text: &str) -> PathBuf {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    pub(crate) fn json(&self, rel: &str, value: &Value) -> PathBuf {
        self.write(rel, &serde_json::to_string_pretty(value).unwrap())
    }

    pub(crate) fn facts(&self, vendor: VendorId) -> Facts {
        Facts::read_in(vendor, &Places::under(vendor, &self.dir), &self.project()).expect("the agent has a sheet")
    }
}

impl Drop for TestHome {
    fn drop(&mut self) {
        HOME.with(|home| *home.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Where the files of `vendor` are in a test: in the home that this thread made, or in one that is not there.
pub(super) fn places(vendor: VendorId) -> Places {
    let home = HOME.with(|home| home.borrow().clone()).unwrap_or_else(|| PathBuf::from("/nonexistent-home-of-a-test"));
    Places::under(vendor, &home)
}
