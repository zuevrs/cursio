//! What the loop keeps for each pull request, in ONE small file of Cursio's home (`pr-loop.json`): the switches, the tries, what stopped
//! it. It is what lets a restart go on where it was and not give three more tries. It is keyed by the address of the pull request, so
//! the next pull request starts with both switches off, as the owner asked. Written whole or not at all (`atomic_file`), by one writer
//! that reads the file again before it changes its own pull request's entry, so that two windows do not lose each other's.

use super::Record;
use crate::{atomic_file, config};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const FILE: &str = "pr-loop.json";

/// How many pull requests the file keeps: the newest touched.
const MOST: usize = 100;

/// The file's content: the pull requests, the oldest touched first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Store {
    loops: Vec<(String, Record)>,
}

/// Whether a record is worth a place in the file: a switch is on, or something was tried or stopped (the cap must outlive the switches).
fn worth_keeping(record: &Record) -> bool {
    record.switches.fix || record.switches.merge || record.tries.sent > 0 || record.fix_stop.is_some() || record.merge_stop.is_some()
}

impl Store {
    /// Where the file is.
    pub(super) fn path() -> PathBuf {
        config::data_dir().join(FILE)
    }

    /// What is in the file, and whether there is a file that cannot be read (it is kept aside before a write takes its place, as every file
    /// of Cursio's own is): an empty store where there is none.
    pub(super) fn read(path: &Path) -> (Store, bool) {
        match std::fs::read(path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(store) => (store, false),
                Err(_) => (Store::default(), true),
            },
            Err(_) => (Store::default(), false),
        }
    }

    /// What is kept for a pull request.
    pub(super) fn get(&self, url: &str) -> Option<&Record> {
        self.loops.iter().find(|(known, _)| known == url).map(|(_, record)| record)
    }

    /// Keeps `record` for a pull request, as the newest touched, and lets the oldest go past `MOST`. A record that holds nothing is not kept.
    pub(super) fn put(&mut self, url: &str, record: &Record) {
        self.loops.retain(|(known, _)| known != url);
        if worth_keeping(record) {
            self.loops.push((url.to_string(), record.clone()));
        }
        let over = self.loops.len().saturating_sub(MOST);
        self.loops.drain(..over);
    }

    /// Writes the file whole, through a link where it is one, without waiting for the disk: it is the window's own thread that writes it.
    /// The failure comes back as the system gave it, so that `io_words::why` can say a full or a read-only disk in its words.
    pub(super) fn write(&self, path: &Path) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        atomic_file::write_quick(path, &bytes, atomic_file::PRIVATE)
    }
}

/// What is kept for a pull request, read fresh from the file. A stop that an older build left for an agent in a Terminal pane is not kept (`Record::heal`).
pub(super) fn load(url: &str) -> Record {
    let mut record = Store::read(&Store::path()).0.get(url).cloned().unwrap_or_default();
    record.heal();
    record
}

/// Keeps `record` for a pull request: the file is read again, the entry is put, and the file is written. A failure to write comes back
/// (the record in memory is still right for this run, and the next change writes again).
pub(super) fn save(url: &str, record: &Record) -> std::io::Result<()> {
    // One writer at a time in this process: what two folders save at once is each its own entry, and neither takes the other's away.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _writing = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let path = Store::path();
    let (mut store, unreadable) = Store::read(&path);
    if unreadable {
        let _ = atomic_file::set_aside(&path, atomic_file::Aside::Copy);
    }
    store.put(url, record);
    store.write(&path)
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;

#[cfg(test)]
mod disk_failure_tests;
