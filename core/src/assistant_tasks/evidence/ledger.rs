//! The results that were taken in, one for each task.
//!
//! A Thread that is told again (a window that was closed and opened, a session that is replayed from the start) gives the same rows again, and a look at the same Worktree gives the same files. What
//! comes of it is the same result, and it is taken in once: the second time says that it is the same, and nothing is made of it, so that no result is shown twice and nothing is started because
//! one came in again.

use super::assess::Assessment;
use super::*;
use std::collections::BTreeMap;

/// The most results that are held. The oldest is let go of when a new one would be beyond that.
pub const MOST_RESULTS: usize = 500;

/// What taking a result in came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// No result of this task was held.
    New,
    /// The same result was held already: the one that is held stays as it is.
    Same,
    /// A result of this task was held, and this says something else: it takes its place.
    Replaced,
}

/// One result for each task.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    results: BTreeMap<String, Assessment>,
}

impl Ledger {
    /// Takes a result in.
    pub fn take(&mut self, result: Assessment) -> Taken {
        let key = result.binding.task.as_str().to_string();
        match self.results.get(&key) {
            Some(held) if held.same_as(&result) => Taken::Same,
            Some(_) => {
                self.results.insert(key, result);
                Taken::Replaced
            }
            None => {
                self.results.insert(key, result);
                self.trim();
                Taken::New
            }
        }
    }

    fn trim(&mut self) {
        while self.results.len() > MOST_RESULTS {
            let oldest = self.results.iter().min_by_key(|(_, result)| result.at).map(|(key, _)| key.clone());
            match oldest {
                Some(key) => {
                    self.results.remove(&key);
                }
                None => break,
            }
        }
    }

    pub fn get(&self, task: &OperationId) -> Option<&Assessment> {
        self.results.get(task.as_str())
    }

    /// Lets go of the result of a task (it was removed), and says whether there was one.
    pub fn forget(&mut self, task: &OperationId) -> bool {
        self.results.remove(task.as_str()).is_some()
    }

    #[cfg(any(test, test_support))]
    pub fn len(&self) -> usize {
        self.results.len()
    }

    /// What is kept of each result to tell a later look from it, by task: nothing of a file is in it.
    #[cfg(any(test, test_support))]
    pub fn stamps(&self) -> BTreeMap<String, Stamp> {
        self.results.iter().filter_map(|(key, result)| result.stamp.clone().map(|stamp| (key.clone(), stamp))).collect()
    }
}
