//! What the window of a Computer asks its far end about the folders of its panes, and how an answer is taken in.
//!
//! The window learns the project and the branch of each pane every little while. For the folders of this Mac that is one piece of work that ends when the
//! slowest folder has (`projects::find_each`, which holds a folder for a second at most). A Computer's folders are far away and any of them may be slow, so there each
//! folder is asked on its own and each answer is taken in as it comes: one question for a folder however many panes are in it (`distinct`), a folder with a
//! question out is not asked again (a disk that never answers costs one question, and no other folder waits for it), no more than `MOST_OUT` questions are out
//! at once (the rest wait for room, the folder that has waited longest first), and an answer counts only for the question that is waited for (`FarAsks::take_in`):
//! what comes after a question was let go of, or after another took its place, is nobody's.
//!
//! There is no window in this file: `project_follow.rs` puts the answers on the panes.

use crate::far::{Far, Question, Told};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

/// The most questions about folders that are out at once. The far end answers `far::AT_ONCE` questions at the same time and takes the rest one after another on the
/// thread that reads them, so a disk that stalls holds up everything behind it; two answers are left for the other questions of the window (the Files panel asks the same way).
pub(super) const MOST_OUT: usize = crate::far::AT_ONCE - 2;

/// The answer to the question of one folder, or why there is none (a Computer that does not answer in its patience, or is not there, is one).
#[derive(Debug)]
pub(super) struct Arrived<T> {
    pub(super) dir: String,
    /// The number of the question it answers (`FarAsks`).
    pub(super) request: u64,
    pub(super) answer: Result<T, String>,
}

impl<T> Arrived<T> {
    pub(super) fn map<U>(self, with: impl FnOnce(T) -> U) -> Arrived<U> {
        Arrived { dir: self.dir, request: self.request, answer: self.answer.map(with) }
    }
}

/// What an answer is to the window.
#[derive(Debug, PartialEq)]
pub(super) enum Taken<T> {
    /// Not the answer to a question that is waited for.
    Late,
    /// The question ended with no answer: the panes keep what they had, and the folder is asked again at the next look.
    Failed,
    Said(T),
}

/// What a look at the folders comes to.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Plan {
    /// The questions to send now: a folder, and the number of its question.
    pub(super) ask: Vec<(String, u64)>,
    /// A folder that was wanted has a question out already, so it was not asked again.
    pub(super) busy: bool,
}

/// The questions that are out, and the folders that wait for room to be asked.
#[derive(Debug, Default)]
pub(super) struct FarAsks {
    /// The folders with a question out, and the number of that question.
    out: HashMap<String, u64>,
    /// The folders of the look that are not asked yet, in the order they are to be asked.
    queue: VecDeque<String>,
    /// The number of the question that each folder was asked by last. A folder that has waited longest is asked first, so that a folder that answered quickly is not
    /// asked again and again while a folder behind it is never asked.
    last_asked: HashMap<String, u64>,
    /// The number of the last question. It only grows, so that no two questions ever have one number.
    last: u64,
    /// The last question before this look. A folder still waiting from a previous look is slow.
    previous: u64,
    /// The folders that a look which was asked for found with a question out. That question may have been asked before what the look is for had happened, so each is asked once
    /// more when it is over; the folders that were not out were asked by the look itself, and are not asked again for it.
    owed: HashSet<String>,
    /// When the last question about each folder ended, answered or not.
    ended: HashMap<String, Instant>,
}

impl FarAsks {
    /// A look at `wanted`, the folders of the panes (each once: `distinct`), with the one in front first. What is out is left alone; the rest is asked as far as `most`
    /// allows and waits for room otherwise (`top_up`).
    pub(super) fn look(&mut self, front: Option<&str>, wanted: &[String], most: usize) -> Plan {
        self.previous = self.last;
        self.last_asked.retain(|dir, _| wanted.contains(dir) || self.out.contains_key(dir));
        let mut next: Vec<&String> = wanted.iter().filter(|dir| !self.out.contains_key(*dir)).collect();
        let busy = next.len() < wanted.len();
        next.sort_by_key(|dir| (Some(dir.as_str()) != front, self.last_asked.get(*dir).copied().unwrap_or(0)));
        self.queue = next.into_iter().cloned().collect();
        Plan { ask: self.top_up(most), busy }
    }

    /// Notes, for a look that was asked for (`Plan::busy`), the folders of `wanted` that it left alone because a question of an earlier look is out: each is asked again when that
    /// question is over. `asked_now` is what the look asked, and those folders were not left alone.
    pub(super) fn owe_busy(&mut self, wanted: &[String], asked_now: &[(String, u64)]) {
        let left_alone = wanted.iter().filter(|dir| self.out.contains_key(*dir) && !asked_now.iter().any(|(asked, _)| asked == *dir));
        self.owed.extend(left_alone.cloned());
    }

    /// Takes from the folders that wait as many as there is room for, and gives them with the numbers of their questions.
    pub(super) fn top_up(&mut self, most: usize) -> Vec<(String, u64)> {
        let mut ask = Vec::new();
        while self.out.len() < most {
            let Some(dir) = self.queue.pop_front() else { break };
            if self.out.contains_key(&dir) {
                continue;
            }
            self.last += 1;
            self.out.insert(dir.clone(), self.last);
            self.last_asked.insert(dir.clone(), self.last);
            ask.push((dir, self.last));
        }
        ask
    }

    /// Takes in what came for a folder. The question is over when it does, whether it was answered or not; a second answer to it, or one to a question that is not out, is `Late`.
    pub(super) fn take_in<T>(&mut self, arrived: Arrived<T>) -> Taken<T> {
        if self.out.get(&arrived.dir) != Some(&arrived.request) {
            return Taken::Late;
        }
        self.out.remove(&arrived.dir);
        self.ended.insert(arrived.dir.clone(), Instant::now());
        let owed = self.owed.remove(&arrived.dir);
        match arrived.answer {
            Ok(said) => {
                if owed {
                    // The question may have been asked before what the look was for happened: the folder is asked once more, before the ones that wait for room.
                    self.queue.push_front(arrived.dir);
                }
                Taken::Said(said)
            }
            Err(_) => Taken::Failed,
        }
    }

    /// Whether `dir` has a question out, or one that ended at `since` or later: a pane that began at `since` and has no project has nothing more to be looked for until the clock
    /// asks, once its folder has been asked about.
    pub(super) fn asked_since(&self, dir: &str, since: Instant) -> bool {
        self.out.contains_key(dir) || self.ended.get(dir).is_some_and(|ended| *ended >= since)
    }

    pub(super) fn slow(&self, dir: &str) -> bool {
        self.out.get(dir).is_some_and(|request| *request <= self.previous)
    }

    /// Whether a question is out or waits for room: the window is waiting for folders.
    pub(super) fn waiting(&self) -> bool {
        !self.out.is_empty() || !self.queue.is_empty()
    }

    /// Lets go of everything that is out or waits, for a connection that is not the one the questions went to (the Computer was changed in Settings) or a window that
    /// stopped listening. What comes for it later is `Late`.
    pub(super) fn forget_all(&mut self) {
        self.out.clear();
        self.queue.clear();
        self.owed.clear();
        self.ended.clear();
    }
}

/// The folders of the panes, each once, in the order of their first pane.
pub(super) fn distinct(dirs: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    dirs.into_iter().filter(|dir| seen.insert(dir.clone())).collect()
}

/// The panes that the answer about `dir` is for: those that are in that folder NOW. A pane that has moved on since the question was asked is in another project than
/// the one that was asked about, and one that has ended keeps what it had. Each pane is its key, whether it has exited, and the folder it is in.
pub(super) fn panes_in<K>(dir: &str, panes: impl IntoIterator<Item = (K, bool, Option<String>)>) -> Vec<K> {
    panes.into_iter().filter(|(_, ended, at)| !ended && at.as_deref() == Some(dir)).map(|(key, ..)| key).collect()
}

/// Sends the questions of a look. `deliver` is called once for each, on a thread of the connection, with the question's folder and number and its answer or why
/// there is none: it must not wait for anything.
pub(super) fn ask_folders(far: &Far, ask: Vec<(String, u64)>, deliver: impl Fn(Arrived<Told>) + Clone + Send + 'static) {
    for (dir, request) in ask {
        let deliver = deliver.clone();
        far.send(Question::Project { dir: dir.clone() }, move |answer| deliver(Arrived { dir, request, answer }));
    }
}

#[cfg(test)]
mod owed_tests;
#[cfg(test)]
mod tests;
